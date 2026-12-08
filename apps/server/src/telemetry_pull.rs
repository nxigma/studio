//! Pulls live spans from `rustnx-telemetry` resources (`GET /_rustnx/telemetry` SSE)
//! whenever a resource with a configured port transitions to `Running`.

use std::sync::Arc;
use std::time::Duration;

use nxigma_studio_orchestrator::{Event, Orchestrator, Status};
use nxigma_studio_telemetry::{RustnxSpan, TelemetryStore, parse_prometheus};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

pub(crate) fn spawn(orchestrator: Orchestrator, store: Arc<TelemetryStore>) {
    let mut rx = orchestrator.subscribe();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(Event::Status { resource, status: Status::Running, .. }) => {
                    let Some(id) = orchestrator.find(&resource) else { continue };
                    let Some(port) = orchestrator.model().resources()[id.index()].port else {
                        continue;
                    };
                    tokio::spawn(follow_resource(orchestrator.clone(), store.clone(), resource.clone(), port));
                    tokio::spawn(scrape_metrics(orchestrator.clone(), store.clone(), resource, port));
                }
                Ok(_) => {}
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            }
        }
    });
}

async fn follow_resource(o: Orchestrator, store: Arc<TelemetryStore>, name: String, port: u16) {
    let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)).await else { return };
    let req = format!(
        "GET /_rustnx/telemetry HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: text/event-stream\r\nConnection: close\r\n\r\n"
    );
    if stream.write_all(req.as_bytes()).await.is_err() {
        return;
    }

    let mut lines = BufReader::new(stream).lines();
    let Ok(Some(status_line)) = lines.next_line().await else { return };
    if !status_line.contains(" 200 ") {
        return; // Not a rustnx-telemetry service; silently ignore.
    }

    // Skip HTTP response headers until the blank line.
    while let Ok(Some(line)) = lines.next_line().await {
        if line.is_empty() {
            break;
        }
    }

    let Some(id) = o.find(&name) else { return };
    while let Ok(Some(line)) = lines.next_line().await {
        if o.status(id) != Status::Running {
            break;
        }
        if let Some(payload) = line.strip_prefix("data:") {
            let json = payload.trim();
            if let Ok(span) = serde_json::from_str::<RustnxSpan>(json) {
                store.ingest_rustnx_span(&name, span);
            }
        }
    }
}

async fn scrape_metrics(o: Orchestrator, store: Arc<TelemetryStore>, name: String, port: u16) {
    let Some(id) = o.find(&name) else { return };
    while o.status(id) == Status::Running {
        match fetch_body(port, "/metrics").await {
            Some((200, body)) => {
                let pts = parse_prometheus(&body);
                if !pts.is_empty() {
                    store.update_metrics(&name, pts);
                }
            }
            Some((404, _)) | Some((405, _)) => return, // Resource doesn't expose /metrics
            _ => {}
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

pub(crate) async fn fetch_body(port: u16, path: &str) -> Option<(u16, String)> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.ok()?;
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).await.ok()?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).await.ok()?;
    let raw = String::from_utf8_lossy(&buf);
    let (head, body) = raw.split_once("\r\n\r\n")?;
    let code: u16 = head.lines().next()?.split_whitespace().nth(1)?.parse().ok()?;
    Some((code, body.to_owned()))
}
