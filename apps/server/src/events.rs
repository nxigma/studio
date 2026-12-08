//! Server-Sent Events endpoint for live resource logs, status updates, and OTLP telemetry.

use std::time::Duration;

use rustnx::web::{CancellationToken, FromServices, Results, SseEvent, SseResponse, WebApplication, WebResult};
use nxigma_studio_orchestrator::{Event, Orchestrator};
use nxigma_studio_telemetry::{TelemetryEvent, TelemetryStore};
use tokio::sync::broadcast::error::RecvError;

pub(crate) fn map_routes(app: &mut WebApplication) -> WebResult<()> {
    app.map_get("/api/events", events)?;
    Ok(())
}

async fn events(
    token: CancellationToken,
    FromServices(o): FromServices<Orchestrator>,
    FromServices(t): FromServices<TelemetryStore>,
) -> SseResponse {
    let rx_orch = o.subscribe();
    let rx_otel = t.subscribe();

    let stream = futures_util::stream::unfold((rx_orch, rx_otel), |(mut rx_o, mut rx_t)| async move {
        loop {
            tokio::select! {
                res = rx_o.recv() => match res {
                    Ok(event) => {
                        let name = match &event {
                            Event::Log(_) => "log",
                            Event::Status { .. } => "status",
                        };
                        if let Ok(sse) = SseEvent::json(&event) {
                            return Some((sse.event(name), (rx_o, rx_t)));
                        }
                    }
                    Err(RecvError::Lagged(n)) => {
                        return Some((SseEvent::comment(format!("lagged {n}")), (rx_o, rx_t)));
                    }
                    Err(RecvError::Closed) => return None,
                },
                res = rx_t.recv() => match res {
                    Ok(event) => {
                        let name = match &event {
                            TelemetryEvent::Trace(_) => "trace",
                            TelemetryEvent::OtelLog(_) => "otel_log",
                            TelemetryEvent::Metrics(_) => "metrics",
                        };
                        if let Ok(sse) = SseEvent::json(&event) {
                            return Some((sse.event(name), (rx_o, rx_t)));
                        }
                    }
                    Err(RecvError::Lagged(n)) => {
                        return Some((SseEvent::comment(format!("telemetry lagged {n}")), (rx_o, rx_t)));
                    }
                    Err(RecvError::Closed) => return None,
                },
            }
        }
    });

    Results::sse(stream)
        .with_keep_alive(Duration::from_secs(15))
        .with_cancellation(token)
}
