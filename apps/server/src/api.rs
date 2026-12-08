//! REST API handlers for inspecting and controlling Studio resources.

use http::StatusCode;
use rustnx::web::{
    FromRoute, FromServices, Results, WebApplication, WebBody, WebError, WebResponse, WebResult,
};
use serde::Serialize;
use nxigma_studio_core::Resource;
use nxigma_studio_orchestrator::{Orchestrator, Status};

use crate::telemetry_pull::fetch_body;

#[derive(Serialize)]
struct ResourceView<'a> {
    #[serde(flatten)]
    resource: &'a Resource,
    url: Option<String>,
    started_at_unix_ms: Option<u64>,
    command_line: String,
    resolved_env: Vec<(String, String)>,
    status: Status,
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
    version: &'static str,
}

pub(crate) fn map_routes(app: &mut WebApplication) -> WebResult<()> {
    app.map_get("/api/health", health)?;
    app.map_get("/api/resources", list_resources)?;
    app.map_get("/api/resources/:name/logs", resource_logs)?;
    app.map_get("/api/resources/:name/openapi", resource_openapi)?;
    app.map_post("/api/resources/:name/start", start_resource)?;
    app.map_post("/api/resources/:name/stop", stop_resource)?;
    app.map_post("/api/resources/:name/restart", restart_resource)?;
    app.map_post("/api/resources/:name/commands/:cmd", run_resource_command)?;
    app.map_post("/api/start", start_all)?;
    app.map_post("/api/stop", stop_all)?;
    Ok(())
}

async fn health() -> WebResult<WebResponse> {
    Results::json(
        StatusCode::OK,
        &Health { status: "ok", version: env!("CARGO_PKG_VERSION") },
    )
}

async fn list_resources(FromServices(o): FromServices<Orchestrator>) -> WebResult<WebResponse> {
    let view: Vec<_> = o
        .model()
        .start_order()
        .into_iter()
        .map(|r| ResourceView {
            resource: r,
            url: r.port.map(|p| format!("http://localhost:{p}")),
            started_at_unix_ms: o.started_at(r.id),
            command_line: o.command_preview(r.id),
            resolved_env: o.resolved_env(r.id),
            status: o.status(r.id),
        })
        .collect();
    Results::json(StatusCode::OK, &view)
}

async fn resource_logs(
    FromRoute(name): FromRoute<String>,
    FromServices(o): FromServices<Orchestrator>,
) -> WebResult<WebResponse> {
    let id = o.find(&name).ok_or_else(|| WebError::NotFound(format!("unknown resource '{name}'")))?;
    Results::json(StatusCode::OK, &o.logs(id))
}

async fn resource_openapi(
    FromRoute(name): FromRoute<String>,
    FromServices(o): FromServices<Orchestrator>,
) -> WebResult<WebResponse> {
    let id = o.find(&name).ok_or_else(|| WebError::NotFound(format!("unknown resource '{name}'")))?;
    let r = &o.model().resources()[id.index()];
    let port = r.port.ok_or_else(|| WebError::NotFound(format!("resource '{name}' has no port")))?;
    let path = r.openapi_path.as_deref().unwrap_or("/openapi.json");
    let (status, body) = fetch_body(port, path)
        .await
        .ok_or_else(|| WebError::NotFound(format!("could not reach {name} at :{port}{path}")))?;
    if status != 200 {
        return Err(WebError::NotFound(format!("{name} returned {status} for {path}")));
    }
    http::Response::builder()
        .status(StatusCode::OK)
        .header(http::header::CONTENT_TYPE, "application/json; charset=utf-8")
        .body(WebBody::from_bytes(body))
        .map_err(|e| WebError::Internal(e.to_string()))
}

async fn start_resource(
    FromRoute(name): FromRoute<String>,
    FromServices(o): FromServices<Orchestrator>,
) -> WebResult<WebResponse> {
    let id = o.find(&name).ok_or_else(|| WebError::NotFound(format!("unknown resource '{name}'")))?;
    o.start(&o.model().resources()[id.index()]);
    Ok(Results::status(StatusCode::ACCEPTED))
}

async fn stop_resource(
    FromRoute(name): FromRoute<String>,
    FromServices(o): FromServices<Orchestrator>,
) -> WebResult<WebResponse> {
    let id = o.find(&name).ok_or_else(|| WebError::NotFound(format!("unknown resource '{name}'")))?;
    o.stop(id);
    Ok(Results::status(StatusCode::ACCEPTED))
}

async fn restart_resource(
    FromRoute(name): FromRoute<String>,
    FromServices(o): FromServices<Orchestrator>,
) -> WebResult<WebResponse> {
    let id = o.find(&name).ok_or_else(|| WebError::NotFound(format!("unknown resource '{name}'")))?;
    o.restart(id).await;
    Ok(Results::status(StatusCode::ACCEPTED))
}

async fn run_resource_command(
    FromRoute((name, cmd)): FromRoute<(String, String)>,
    FromServices(o): FromServices<Orchestrator>,
) -> WebResult<WebResponse> {
    let id = o.find(&name).ok_or_else(|| WebError::NotFound(format!("unknown resource '{name}'")))?;
    o.run_command(id, &cmd).map_err(WebError::NotFound)?;
    Ok(Results::status(StatusCode::ACCEPTED))
}

async fn start_all(FromServices(o): FromServices<Orchestrator>) -> WebResult<WebResponse> {
    o.start_all().await;
    Ok(Results::status(StatusCode::ACCEPTED))
}

async fn stop_all(FromServices(o): FromServices<Orchestrator>) -> WebResult<WebResponse> {
    o.stop_all().await;
    Ok(Results::status(StatusCode::ACCEPTED))
}
