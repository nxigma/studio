//! Readiness checking: probes a resource's port until it is ready or times out.

use std::sync::Arc;
use std::time::Duration;

use nxigma_studio_core::{ReadyCheck, Resource};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::state::StateStore;
use crate::status::Status;

const PROBE_INTERVAL: Duration = Duration::from_millis(250);
const PROBE_TIMEOUT: Duration = Duration::from_secs(1);

/// Polls the check; marks `Running`, or `Failed` (and stops the process) when it
/// does not pass within the resource's timeout.
pub(crate) async fn await_ready(state: Arc<StateStore>, r: Resource, check: ReadyCheck) {
    let port = r.port.expect("validated by StudioBuilder::build");
    let deadline = tokio::time::Instant::now() + r.ready_timeout;
    loop {
        if state.status(r.id) != Status::Starting {
            return; // exited, stopped or failed meanwhile
        }
        if probe(&check, port).await {
            state.transition(r.id, |s| (*s == Status::Starting).then_some(Status::Running));
            return;
        }
        if tokio::time::Instant::now() >= deadline {
            let secs = r.ready_timeout.as_secs_f32();
            let failed = state.transition(r.id, |s| {
                (*s == Status::Starting).then(|| Status::Failed { error: format!("not ready after {secs}s") })
            });
            if failed {
                state.signal_stop(r.id);
            }
            return;
        }
        tokio::time::sleep(PROBE_INTERVAL).await;
    }
}

/// One readiness probe against `127.0.0.1:<port>`.
async fn probe(check: &ReadyCheck, port: u16) -> bool {
    let attempt = async {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.ok()?;
        match check {
            ReadyCheck::Tcp => Some(true),
            ReadyCheck::Http { path } => {
                let path = if path.starts_with('/') { path.clone() } else { format!("/{path}") };
                let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
                stream.write_all(req.as_bytes()).await.ok()?;
                let mut buf = [0u8; 64];
                let n = stream.read(&mut buf).await.ok()?;
                // "HTTP/1.1 200 OK" -> second token is the status code
                let head = std::str::from_utf8(&buf[..n]).ok()?;
                let code: u16 = head.split_whitespace().nth(1)?.parse().ok()?;
                Some((200..300).contains(&code))
            }
        }
    };
    matches!(tokio::time::timeout(PROBE_TIMEOUT, attempt).await, Ok(Some(true)))
}
