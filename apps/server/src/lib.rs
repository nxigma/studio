//! studio-server: hosts the Studio REST API, SSE stream, and embedded dashboard.

mod api;
mod assets;
mod events;
mod mcp;
mod telemetry;
mod telemetry_pull;

use std::sync::Arc;
use std::time::Duration;

use rustnx::web::WebApplication;
pub use nxigma_studio_core::Studio;
use nxigma_studio_core::StudioBuilder;
use nxigma_studio_orchestrator::Orchestrator;
use nxigma_studio_telemetry::TelemetryStore;

/// Runs Studio for the given application model: starts the orchestrator,
/// the dashboard and the API. Command-line args are passed to RustNX
/// configuration (e.g. `--Server:Port=3100`).
///
/// ```no_run
/// # async fn demo() -> Result<(), Box<dyn std::error::Error>> {
/// let mut studio = nxigma_studio::Studio::builder();
/// studio.add_executable("hello", "echo", &["hi"]);
/// nxigma_studio::run(studio).await
/// # }
/// ```
pub async fn run(studio: StudioBuilder) -> Result<(), Box<dyn std::error::Error>> {
    let mut builder = WebApplication::builder_with_args(std::env::args().skip(1));

    let port = builder
        .configuration()
        .get_string("Server:Port")
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(3000);

    builder.add_cors(|cors| {
        cors.add_default_policy(|policy| {
            policy
                .with_origins(["https://localhost:5"])
                .with_methods(["GET", "POST"])
                .with_headers(["Authorization", "Content-Type"])
                .with_exposed_headers(["X-Request-Id"])
                .allow_credentials()
                .set_preflight_max_age(600);
        })
        .add_policy("PartnerOnly", |policy| {
            policy.is_origin_allowed(|origin| origin.ends_with(".partner.dev"));
        });
    });

    let auto_start = builder
        .configuration()
        .get_string("Studio:AutoStart")
        .map(|v| !v.eq_ignore_ascii_case("false"))
        .unwrap_or(true);

    let orchestrator = Orchestrator::new(Arc::new(studio.build()?))
        .with_otlp_endpoint(format!("http://127.0.0.1:{port}"));
    let handle = orchestrator.clone();

    builder.services().add_instance(orchestrator);
    builder.services().add_instance(TelemetryStore::new());

    let mut app = builder.try_build()?;
    let telemetry_store = app.services().get::<TelemetryStore>()?;

    api::map_routes(&mut app)?;
    events::map_routes(&mut app)?;
    mcp::map_routes(&mut app)?;
    telemetry::map_routes(&mut app)?;
    assets::map_routes(&mut app)?;

    telemetry_pull::spawn(handle.clone(), telemetry_store);
    handle.start_watching();
    if auto_start {
        handle.start_all().await;
    }

    let result = app.run(([127, 0, 0, 1], port)).await;
    // Never leave child processes or containers behind.
    handle.shutdown(Duration::from_secs(10)).await;
    result?;
    Ok(())
}
