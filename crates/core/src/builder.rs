//! Fluent API used to describe the application (the "AppHost" API).

use std::collections::HashSet;
use std::time::Duration;

use crate::error::ModelError;
use crate::graph::topo_order;
use crate::model::StudioModel;
use crate::resource::{
    CustomCommand, DEFAULT_READY_TIMEOUT, ReadyCheck, Resource, ResourceId, ResourceKind,
};

/// Entry point: `Studio::builder()`.
pub struct Studio;

impl Studio {
    pub fn builder() -> StudioBuilder {
        StudioBuilder::default()
    }
}

#[derive(Default)]
pub struct StudioBuilder {
    resources: Vec<Resource>,
}

/// Configures the resource that was just added.
pub struct ResourceBuilder<'a> {
    resource: &'a mut Resource,
}

impl StudioBuilder {
    fn add(&mut self, name: &str, kind: ResourceKind) -> ResourceBuilder<'_> {
        let id = ResourceId::new(self.resources.len());
        self.resources.push(Resource {
            id,
            name: name.to_owned(),
            kind,
            port: None,
            env: Vec::new(),
            working_dir: None,
            volumes: Vec::new(),
            args: Vec::new(),
            references: Vec::new(),
            ready: None,
            ready_timeout: DEFAULT_READY_TIMEOUT,
            watch: false,
            openapi_path: None,
            connection_string: None,
            commands: Vec::new(),
        });
        ResourceBuilder { resource: self.resources.last_mut().unwrap() }
    }

    pub fn add_project(&mut self, name: &str, path: &str) -> ResourceBuilder<'_> {
        self.add(name, ResourceKind::Project { path: path.to_owned() })
    }

    pub fn add_executable(&mut self, name: &str, command: &str, args: &[&str]) -> ResourceBuilder<'_> {
        self.add(
            name,
            ResourceKind::Executable {
                command: command.to_owned(),
                args: args.iter().map(|a| (*a).to_owned()).collect(),
            },
        )
    }

    pub fn add_container(&mut self, name: &str, image: &str) -> ResourceBuilder<'_> {
        self.add(name, ResourceKind::Container { image: image.to_owned() })
    }

    /// Adds a Node/TypeScript script run via `npm run <script>` inside `path`.
    pub fn add_npm(&mut self, name: &str, path: &str, script: &str) -> ResourceBuilder<'_> {
        self.add_executable(name, "npm", &["run", script])
            .with_working_dir(path)
            .with_env("BROWSER", "none")
    }

    /// Adds a Bun/TypeScript script run via `bun run <script>` inside `path`.
    pub fn add_bun(&mut self, name: &str, path: &str, script: &str) -> ResourceBuilder<'_> {
        self.add_executable(name, "bun", &["run", script])
            .with_working_dir(path)
    }

    /// Adds a TSNX TypeScript project (`npm run dev` inside `path`).
    pub fn add_tsnx(&mut self, name: &str, path: &str) -> ResourceBuilder<'_> {
        self.add_npm(name, path, "dev")
    }

    /// Adds a Postgres 16 container (`:5432`) with TCP readiness and a `ConnectionStrings__<name>` value.
    pub fn add_postgres(&mut self, name: &str) -> ResourceBuilder<'_> {
        self.add_container(name, "postgres:16")
            .with_port(5432)
            .with_env("POSTGRES_USER", "postgres")
            .with_env("POSTGRES_PASSWORD", "postgres")
            .with_env("POSTGRES_DB", name)
            .with_tcp_health()
            .with_connection_string(format!("postgres://postgres:postgres@localhost:5432/{name}"))
    }

    /// Adds a Redis 7 container (`:6379`) with TCP readiness and a `ConnectionStrings__<name>` value.
    pub fn add_redis(&mut self, name: &str) -> ResourceBuilder<'_> {
        self.add_container(name, "redis:7-alpine")
            .with_port(6379)
            .with_tcp_health()
            .with_connection_string("redis://localhost:6379")
    }

    /// Validates names, readiness checks and the dependency graph.
    pub fn build(self) -> Result<StudioModel, ModelError> {
        let mut seen = HashSet::new();
        for r in &self.resources {
            if !seen.insert(r.name.as_str()) {
                return Err(ModelError::DuplicateName(r.name.clone()));
            }
        }
        if let Some(r) = self.resources.iter().find(|r| r.ready.is_some() && r.port.is_none()) {
            return Err(ModelError::ReadyCheckWithoutPort(r.name.clone()));
        }
        let order = topo_order(&self.resources)?;
        Ok(StudioModel::new(self.resources, order))
    }
}

impl ResourceBuilder<'_> {
    pub fn id(&self) -> ResourceId {
        self.resource.id
    }

    pub fn with_port(self, port: u16) -> Self {
        self.resource.port = Some(port);
        self
    }

    pub fn with_env(self, key: &str, value: &str) -> Self {
        self.resource.env.push((key.to_owned(), value.to_owned()));
        self
    }

    /// Sets the working directory for `Project` or `Executable` resources.
    pub fn with_working_dir(self, dir: &str) -> Self {
        self.resource.working_dir = Some(dir.to_owned());
        self
    }

    /// Overrides the executable runner (e.g. `"bun"`, `"pnpm"`, `"tsnx"`).
    /// When switching from `npm`/`bun`/`pnpm` to a direct CLI like `"tsnx"`,
    /// a leading `"run"` subcommand is removed automatically (`tsnx dev`).
    pub fn with_runner(self, runner: &str) -> Self {
        if let ResourceKind::Executable { command, args } = &mut self.resource.kind {
            *command = runner.to_owned();
            let is_pkg_mgr = matches!(runner, "npm" | "bun" | "pnpm" | "yarn");
            if !is_pkg_mgr && args.first().is_some_and(|a| a == "run") {
                args.remove(0);
            } else if is_pkg_mgr && args.len() == 1 {
                args.insert(0, "run".to_owned());
            }
        }
        self
    }

    /// Overrides the script/subcommand for `add_tsnx`, `add_npm`, or `add_bun` (e.g. `"start"`).
    pub fn with_script(self, script: &str) -> Self {
        if let ResourceKind::Executable { args, .. } = &mut self.resource.kind {
            if args.first().is_some_and(|a| a == "run") && args.len() >= 2 {
                args[1] = script.to_owned();
            } else if !args.is_empty() {
                args[0] = script.to_owned();
            } else {
                args.push(script.to_owned());
            }
        }
        self
    }

    /// Mounts a host path or named volume into a container (`-v <host>:<container>`).
    pub fn with_volume(self, host: &str, container: &str) -> Self {
        self.resource.volumes.push((host.to_owned(), container.to_owned()));
        self
    }

    /// Appends extra CLI arguments to the resource (`docker run <image> <args>`,
    /// `cargo run -- <args>`, or executable `<args>`).
    pub fn with_args(self, args: &[&str]) -> Self {
        self.resource.args.extend(args.iter().map(|a| (*a).to_owned()));
        self
    }

    /// Path where this service serves its OpenAPI JSON spec (e.g. `"/openapi.json"`).
    pub fn with_openapi(self, path: &str) -> Self {
        self.resource.openapi_path = Some(path.to_owned());
        self
    }

    /// Ready once `GET <path>` on the resource's port returns 2xx.
    pub fn with_http_health(self, path: &str) -> Self {
        self.resource.ready = Some(ReadyCheck::Http { path: path.to_owned() });
        self
    }

    /// Ready once the resource's port accepts TCP connections.
    pub fn with_tcp_health(self) -> Self {
        self.resource.ready = Some(ReadyCheck::Tcp);
        self
    }

    /// How long to wait for readiness before marking the resource failed.
    pub fn with_ready_timeout(self, timeout: Duration) -> Self {
        self.resource.ready_timeout = timeout;
        self
    }

    /// Automatically restarts this project when source files change.
    pub fn with_watch(self) -> Self {
        self.resource.watch = true;
        self
    }

    /// Connection string injected as `ConnectionStrings__<name>` into dependents.
    pub fn with_connection_string(self, value: impl Into<String>) -> Self {
        self.resource.connection_string = Some(value.into());
        self
    }

    /// Registers a custom action button on this resource (run on demand from the dashboard/API).
    pub fn with_command(self, name: &str, command: &str, args: &[&str]) -> Self {
        self.resource.commands.push(CustomCommand {
            name: name.to_owned(),
            command: command.to_owned(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
        });
        self
    }

    /// Declares that this resource depends on `other` (started after it).
    pub fn with_reference(self, other: ResourceId) -> Self {
        self.resource.references.push(other);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_valid_model() {
        let mut b = Studio::builder();
        let db = b.add_container("db", "postgres:16").with_port(5432).id();
        b.add_project("api", "apps/api").with_reference(db);
        let m = b.build().unwrap();
        assert_eq!(m.start_order()[0].name, "db");
        assert_eq!(m.resources().len(), 2);
    }

    #[test]
    fn ready_check_requires_port() {
        let mut b = Studio::builder();
        b.add_project("a", "a").with_http_health("/health");
        assert_eq!(b.build().unwrap_err(), ModelError::ReadyCheckWithoutPort("a".into()));
    }

    #[test]
    fn rejects_duplicates() {
        let mut b = Studio::builder();
        b.add_project("a", "a");
        b.add_project("a", "b");
        assert_eq!(b.build().unwrap_err(), ModelError::DuplicateName("a".into()));
    }

    #[test]
    fn cycles_are_rejected_through_build() {
        let mut b = Studio::builder();
        let a = b.add_project("a", "a").id();
        let c = b.add_project("c", "c").with_reference(a).id();
        b.resources[a.index()].references.push(c);
        assert!(matches!(b.build(), Err(ModelError::Cycle(_))));
    }

    #[test]
    fn ts_presets_set_working_dir_and_script() {
        let mut b = Studio::builder();
        b.add_tsnx("ts-api", "apps/ts-api").with_port(4000);
        b.add_tsnx("ts-cli", "apps/ts-cli").with_runner("tsnx").with_script("start");
        b.add_bun("worker", "apps/worker", "start").with_script("watch");
        let m = b.build().unwrap();
        assert_eq!(m.resources()[0].working_dir.as_deref(), Some("apps/ts-api"));
        assert!(matches!(
            &m.resources()[1].kind,
            ResourceKind::Executable { command, args } if command == "tsnx" && args == &["start"]
        ));
        assert!(matches!(
            &m.resources()[2].kind,
            ResourceKind::Executable { command, args } if command == "bun" && args == &["run", "watch"]
        ));
    }

    #[test]
    fn presets_configure_ports_health_and_connection_strings() {
        let mut b = Studio::builder();
        b.add_postgres("pg").with_volume("pgdata", "/var/lib/postgresql/data");
        b.add_redis("cache").with_args(&["--appendonly", "yes"]);
        let m = b.build().unwrap();
        let pg = &m.resources()[0];
        let cache = &m.resources()[1];
        assert_eq!(pg.port, Some(5432));
        assert_eq!(pg.volumes, vec![("pgdata".into(), "/var/lib/postgresql/data".into())]);
        assert_eq!(pg.ready, Some(ReadyCheck::Tcp));
        assert_eq!(pg.connection_string.as_deref(), Some("postgres://postgres:postgres@localhost:5432/pg"));
        assert_eq!(cache.port, Some(6379));
        assert_eq!(cache.args, vec!["--appendonly", "yes"]);
        assert_eq!(cache.connection_string.as_deref(), Some("redis://localhost:6379"));
    }
}
