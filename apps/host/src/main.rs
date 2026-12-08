//! Sample Studio host (the equivalent of Aspire's AppHost).
//! Describe your application here; `cargo run -p studio-host` starts it all.

use studio_server::Studio;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut studio = Studio::builder();

    let api = studio
        .add_project("api", "samples/api")
        .with_port(5100)
        .with_http_health("/health") // dependents wait until this returns 2xx
        .with_openapi("/openapi.json")
        .with_watch()
        .with_env("APP_GREETING", "hello from studio")
        .with_command("health-ping", "curl", &["-s", "http://127.0.0.1:5100/health"])
        .id();

    // Discovers the api through `services__api__url`.
    studio
        .add_executable(
            "poller",
            "sh",
            &["-c", "while true; do echo \"GET $services__api__url/ -> $(curl -s $services__api__url/)\"; sleep 2; done"],
        )
        .with_reference(api);

    studio_server::run(studio).await
}
