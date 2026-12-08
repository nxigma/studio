//! OTLP/HTTP JSON ingest (`/v1/*`) and dashboard query (`/api/telemetry/*`).

use http::StatusCode;
use rustnx::web::{FromBody, FromServices, Results, WebApplication, WebResponse, WebResult};
use serde::Serialize;
use nxigma_studio_telemetry::TelemetryStore;
use nxigma_studio_telemetry::otlp::{ExportLogsServiceRequest, ExportTraceServiceRequest};

#[derive(Serialize)]
struct OtlpAck {}

pub(crate) fn map_routes(app: &mut WebApplication) -> WebResult<()> {
    // Standard OTLP/HTTP JSON endpoints.
    app.map_post("/v1/traces", ingest_traces)?;
    app.map_post("/v1/logs", ingest_logs)?;

    // Dashboard query endpoints.
    app.map_get("/api/telemetry/traces", list_traces)?;
    app.map_get("/api/telemetry/logs", list_logs)?;
    app.map_get("/api/telemetry/metrics", list_metrics)?;
    app.map_get("/api/telemetry/metrics/history", list_metrics_history)?;
    app.map_delete("/api/telemetry", clear_telemetry)?;
    Ok(())
}

async fn ingest_traces(
    FromBody(req): FromBody<ExportTraceServiceRequest>,
    FromServices(store): FromServices<TelemetryStore>,
) -> WebResult<WebResponse> {
    store.ingest_traces(req);
    Results::json(StatusCode::OK, &OtlpAck {})
}

async fn ingest_logs(
    FromBody(req): FromBody<ExportLogsServiceRequest>,
    FromServices(store): FromServices<TelemetryStore>,
) -> WebResult<WebResponse> {
    store.ingest_logs(req);
    Results::json(StatusCode::OK, &OtlpAck {})
}

async fn list_traces(FromServices(store): FromServices<TelemetryStore>) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &store.traces())
}

async fn list_logs(FromServices(store): FromServices<TelemetryStore>) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &store.logs())
}

async fn list_metrics(FromServices(store): FromServices<TelemetryStore>) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &store.metrics())
}

async fn list_metrics_history(FromServices(store): FromServices<TelemetryStore>) -> WebResult<WebResponse> {
    Results::json(StatusCode::OK, &store.metrics_history())
}

async fn clear_telemetry(FromServices(store): FromServices<TelemetryStore>) -> WebResult<WebResponse> {
    store.clear();
    Ok(Results::no_content())
}
