//! Sample service started by Studio.
//! Demonstrates `rustnx-telemetry`, `rustnx-resilience`, and `rustnx-openapi`.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use http::StatusCode;
use rustnx::openapi::{
    OpenApiWebApplicationBuilderExt, OpenApiWebApplicationExt, ScalarOptions,
    ScalarWebApplicationExt,
};
use rustnx::web::{Results, WebApplication};
use rustnx_resilience::{ResiliencePipelineBuilder, RetryOptions};
use rustnx_telemetry::{TelemetryServiceCollectionExt, TelemetryWebApplicationExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(5000);
    let greeting = std::env::var("APP_GREETING").unwrap_or_else(|_| "hello".into());
    let service_name = std::env::var("STUDIO_RESOURCE_NAME").unwrap_or_else(|_| "sample-api".into());

    let mut builder = WebApplication::builder();
    builder.add_openapi_default();
    builder.services().add_telemetry(|o| {
        o.service_name = service_name;
    });

    let mut app = builder.try_build()?;
    app.use_telemetry();

    let attempts = Arc::new(AtomicUsize::new(0));
    let pipeline = Arc::new(
        ResiliencePipelineBuilder::<&'static str, &'static str>::new()
            .with_timeout(Duration::from_secs(2))
            .with_retry(RetryOptions::constant(3, Duration::from_millis(20)))
            .build(),
    );

    app.api_get("/", move || {
        let greeting = greeting.clone();
        async move { Results::text(StatusCode::OK, greeting) }
    })?;

    // Exercises resilience retry + timeout; visible in Studio Traces.
    app.api_get("/work", move || {
        let pipeline = pipeline.clone();
        let attempts = attempts.clone();
        async move {
            let res = pipeline
                .execute(|_| {
                    let attempts = attempts.clone();
                    async move {
                        let n = attempts.fetch_add(1, Ordering::Relaxed);
                        if n % 2 == 1 {
                            Err("transient")
                        } else {
                            Ok("work ok")
                        }
                    }
                })
                .await;
            match res {
                Ok(msg) => Results::text(StatusCode::OK, msg),
                Err(_) => Results::text(StatusCode::SERVICE_UNAVAILABLE, "failed"),
            }
        }
    })?;

    app.api_get("/health", || async { Results::text(StatusCode::OK, "ok") })?;
    app.map_openapi("/openapi.json")?;
    app.map_scalar_with("/scalar", ScalarOptions::new().with_openapi_url("/openapi.json"))?;
    app.map_telemetry("/_rustnx/telemetry")?;
    app.map_metrics("/metrics")?;

    println!("sample-api listening on :{port}");
    app.run(([127, 0, 0, 1], port)).await?;
    Ok(())
}
