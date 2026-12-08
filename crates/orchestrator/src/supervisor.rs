//! Watches one running process: captures its output and records how it ended.

use std::process::Stdio;
use std::sync::Arc;

use nxigma_studio_core::{Resource, ResourceKind};
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Notify;

use crate::command::container_name;
use crate::state::StateStore;
use crate::status::{LogLine, Status};

pub(crate) async fn supervise(state: Arc<StateStore>, r: Resource, mut child: Child, stop: Arc<Notify>) {
    let out = child.stdout.take().map(|s| tokio::spawn(pump(state.clone(), r.clone(), "stdout", s)));
    let err = child.stderr.take().map(|s| tokio::spawn(pump(state.clone(), r.clone(), "stderr", s)));

    let status = tokio::select! {
        res = child.wait() => match res {
            Ok(s) => Status::Exited { code: s.code() },
            Err(e) => Status::Failed { error: e.to_string() },
        },
        _ = stop.notified() => {
            if matches!(r.kind, ResourceKind::Container { .. }) {
                // Killing the docker client does not stop the container.
                let _ = Command::new("docker").args(["stop", &container_name(&r)])
                    .stdout(Stdio::null()).stderr(Stdio::null()).status().await;
            }
            let _ = child.kill().await;
            Status::Stopped
        }
    };
    for h in [out, err].into_iter().flatten() {
        let _ = h.await;
    }
    // Keep a more specific failure (e.g. "not ready") instead of "stopped".
    state.transition(r.id, |s| (!matches!(s, Status::Failed { .. })).then_some(status));
}

pub(crate) async fn pump(state: Arc<StateStore>, r: Resource, stream: &'static str, rd: impl AsyncRead + Unpin) {
    let mut lines = BufReader::new(rd).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        state.push_log(r.id, LogLine { resource: r.name.clone(), stream, line });
    }
}
