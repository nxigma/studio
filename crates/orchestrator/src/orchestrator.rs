//! The public orchestrator: decides *when* resources start and stop.
//!
//! Lifecycle of a resource:
//! `NotStarted -> Waiting (for dependencies) -> Starting (spawned, not ready)
//!  -> Running (ready) -> Exited | Stopped | Failed`.
//! Resources without a readiness check go straight from `Starting` to `Running`.
//!
//! Spawning is in [`command`], output capture in [`supervisor`], readiness
//! probing in [`readiness`], and shared state in [`state`].

use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use nxigma_studio_core::{Resource, ResourceId, StudioModel};
use tokio::process::Command;
use tokio::sync::broadcast;

use crate::state::StateStore;
use crate::status::{Event, LogLine, Status};
use crate::{command, readiness, supervisor, watcher};

const POLL: Duration = Duration::from_millis(50);

#[derive(Clone)]
pub struct Orchestrator {
    model: Arc<StudioModel>,
    state: Arc<StateStore>,
    otlp_endpoint: Option<String>,
}

impl Orchestrator {
    pub fn new(model: Arc<StudioModel>) -> Self {
        let state = Arc::new(StateStore::new(model.clone()));
        Self { model, state, otlp_endpoint: None }
    }

    pub fn with_otlp_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.otlp_endpoint = Some(endpoint.into());
        self
    }

    pub fn model(&self) -> &StudioModel {
        &self.model
    }

    pub fn status(&self, id: ResourceId) -> Status {
        self.state.status(id)
    }

    pub fn started_at(&self, id: ResourceId) -> Option<u64> {
        self.state.started_at(id)
    }

    pub fn logs(&self, id: ResourceId) -> Vec<LogLine> {
        self.state.logs(id)
    }

    pub fn find(&self, name: &str) -> Option<ResourceId> {
        self.model.resources().iter().find(|r| r.name == name).map(|r| r.id)
    }

    /// Returns all environment variables Studio injects for `id` (including discovery & OTLP).
    pub fn resolved_env(&self, id: ResourceId) -> Vec<(String, String)> {
        command::environment(&self.model, self.resource(id), self.otlp_endpoint.as_deref())
    }

    /// Human-readable command string that runs `id`.
    pub fn command_preview(&self, id: ResourceId) -> String {
        command::preview(self.resource(id))
    }

    /// Runs a custom command registered via `with_command(...)`, streaming its output to the resource's logs.
    pub fn run_command(&self, id: ResourceId, cmd_name: &str) -> Result<(), String> {
        let r = self.resource(id).clone();
        let spec = r
            .commands
            .iter()
            .find(|c| c.name == cmd_name)
            .cloned()
            .ok_or_else(|| format!("unknown command '{cmd_name}' on resource '{}'", r.name))?;

        let env = command::environment(&self.model, &r, self.otlp_endpoint.as_deref());
        let state = self.state.clone();
        tokio::spawn(async move {
            state.push_log(
                r.id,
                LogLine {
                    resource: r.name.clone(),
                    stream: "stdout",
                    line: format!("[studio] running command '{}'...", spec.name),
                },
            );
            let mut cmd = Command::new(&spec.command);
            if let Some(dir) = &r.working_dir {
                cmd.current_dir(dir);
            }
            cmd.args(&spec.args)
                .envs(env)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .stdin(Stdio::null());
            match cmd.spawn() {
                Ok(mut child) => {
                    let out = child.stdout.take().map(|s| tokio::spawn(supervisor::pump(state.clone(), r.clone(), "stdout", s)));
                    let err = child.stderr.take().map(|s| tokio::spawn(supervisor::pump(state.clone(), r.clone(), "stderr", s)));
                    let code = child.wait().await.ok().and_then(|s| s.code());
                    for h in [out, err].into_iter().flatten() {
                        let _ = h.await;
                    }
                    state.push_log(
                        r.id,
                        LogLine {
                            resource: r.name.clone(),
                            stream: "stdout",
                            line: format!("[studio] command '{}' finished ({:?})", spec.name, code),
                        },
                    );
                }
                Err(e) => {
                    state.push_log(
                        r.id,
                        LogLine {
                            resource: r.name.clone(),
                            stream: "stderr",
                            line: format!("[studio] command '{}' failed: {e}", spec.name),
                        },
                    );
                }
            }
        });
        Ok(())
    }

    /// Live log + status stream for all resources.
    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.state.subscribe()
    }

    fn resource(&self, id: ResourceId) -> &Resource {
        &self.model.resources()[id.index()]
    }

    /// Starts every resource. Each one waits for its dependencies to be ready.
    pub async fn start_all(&self) {
        for r in self.model.start_order() {
            self.start(r);
        }
    }

    /// Starts one resource (and, transitively, any dependency that is not running).
    /// Returns immediately; follow progress through `status` / `subscribe`.
    pub fn start(&self, r: &Resource) {
        let claimed = self.state.transition(r.id, |s| (!s.is_active()).then_some(Status::Waiting));
        if claimed {
            tokio::spawn(self.clone().launch(r.clone()));
        }
    }

    pub async fn stop_all(&self) {
        for r in self.model.start_order().into_iter().rev() {
            self.stop(r.id);
        }
    }

    pub fn stop(&self, id: ResourceId) {
        // Still waiting for dependencies: nothing to kill, just cancel the launch.
        let cancelled = self.state.transition(id, |s| (*s == Status::Waiting).then_some(Status::Stopped));
        if !cancelled {
            self.state.signal_stop(id);
        }
    }

    /// Stops one resource, waits briefly for it to exit, and starts it again.
    pub async fn restart(&self, id: ResourceId) {
        self.stop(id);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while tokio::time::Instant::now() < deadline && self.status(id).is_active() {
            tokio::time::sleep(POLL).await;
        }
        self.start(&self.resource(id).clone());
    }

    /// Starts background file watchers for every `with_watch()` project.
    pub fn start_watching(&self) {
        watcher::spawn_all(self, &self.state);
    }

    /// Stops everything and waits (up to `timeout`) until nothing is active.
    pub async fn shutdown(&self, timeout: Duration) {
        self.state.stop_watchers();
        self.stop_all().await;
        let deadline = tokio::time::Instant::now() + timeout;
        while tokio::time::Instant::now() < deadline {
            if !self.model.resources().iter().any(|r| self.status(r.id).is_active()) {
                return;
            }
            tokio::time::sleep(POLL).await;
        }
    }

    async fn launch(self, r: Resource) {
        if !self.wait_for_dependencies(&r).await {
            return;
        }

        let mut cmd = command::build(&self.model, &r, self.otlp_endpoint.as_deref());
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null()).kill_on_drop(true);
        let spawned = cmd.spawn();

        // Publish the result unless stop() won the race while we were waiting.
        match spawned {
            Ok(mut child) => {
                let accepted = self.state.transition(r.id, |s| (*s == Status::Waiting).then_some(Status::Starting));
                if !accepted {
                    let _ = child.kill().await;
                    return;
                }
                let stop = self.state.new_stop_signal(r.id);
                tokio::spawn(supervisor::supervise(self.state.clone(), r.clone(), child, stop));
                match r.ready.clone() {
                    None => {
                        self.state.transition(r.id, |s| (*s == Status::Starting).then_some(Status::Running));
                    }
                    Some(check) => {
                        tokio::spawn(readiness::await_ready(self.state.clone(), r, check));
                    }
                }
            }
            Err(e) => {
                self.state.transition(r.id, |s| {
                    (*s == Status::Waiting).then(|| Status::Failed { error: e.to_string() })
                });
            }
        }
    }

    /// Waits until every dependency is `Running`, starting those that are not.
    /// Returns `false` if the launch must be abandoned (stopped, or a dependency failed).
    async fn wait_for_dependencies(&self, r: &Resource) -> bool {
        for &dep in &r.references {
            self.start(self.resource(dep)); // no-op when already active
            loop {
                if self.status(r.id) != Status::Waiting {
                    return false; // stopped while waiting
                }
                match self.status(dep) {
                    Status::Running => break,
                    Status::Failed { .. } | Status::Exited { .. } | Status::Stopped => {
                        let name = self.resource(dep).name.clone();
                        self.state.transition(r.id, |s| {
                            (*s == Status::Waiting)
                                .then(|| Status::Failed { error: format!("dependency '{name}' is not running") })
                        });
                        return false;
                    }
                    _ => tokio::time::sleep(POLL).await,
                }
            }
        }
        true
    }
}
