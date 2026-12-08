<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="apps/dashboard/public/nxigma-appicon-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="apps/dashboard/public/nxigma-appicon-light.svg" />
    <img src="apps/dashboard/public/nxigma-appicon-light.svg" alt="Nxigma Studio" width="72" height="72" />
  </picture>

  <h1>Nxigma Studio</h1>
  <p>
    <strong>Code-first local dev orchestrator and live diagnostic dashboard for <a href="https://github.com/nxigma/rustnx">RustNX</a> &amp; <a href="https://github.com/nxigma/tsnx">TSNX</a>.</strong>
  </p>
</div>

> **Positioning:** Nxigma Studio is **.NET Aspire for Rust / RustNX** — built for the *local inner-loop* while developing on your machine. It is **not** a production observability platform like Grafana:
> - Studio **starts, wires, and watches** your local projects and containers (`PORT`, `services__*`, `ConnectionStrings__*`, `OTEL_*`, readiness checks, file-watch auto-restart).
> - Its Console, Structured Logs, Traces, and Metrics views are **in-memory** for live debugging during a dev session, not long-term production retention or alerting.

## Features

- **Code-first AppHost (`studio-core`)**: Define `Project` (RustNX), `add_tsnx` / `add_npm` / `add_bun` (TSNX / Node / Bun), `Executable`, `Container`, `add_postgres`, and `add_redis` resources with dependencies (`with_reference`), `with_working_dir`, HTTP/TCP readiness checks, volumes, extra args, custom commands (`with_command`), and file watching (`with_watch`).
- **Orchestrator (`studio-orchestrator`)**: Dependency-ordered startup with readiness gates, automatic `PORT`, `services__<name>__url`, `ConnectionStrings__<name>`, and `OTEL_*` env injection, bounded log buffers, file watcher auto-restart, and clean shutdown.
- **Telemetry (`studio-telemetry`)**: OTLP/HTTP JSON ingest (`POST /v1/traces`, `POST /v1/logs`), automatic live span pull (`/_rustnx/telemetry`) and Prometheus `/metrics` scraping from `rustnx-telemetry` services.
- **Dashboard (`apps/dashboard`)**: Svelte 5 + Vite + Tailwind v4 UI embedded into `studio-server` (`rust-embed` + `map_assets`), featuring Light/Dark/System theme switcher, **Resources** (Table, Dependency Graph, Details & Masked Env Inspector), **Console** logs, **Structured** logs, **Traces** (Waterfall Timeline), **Metrics** (time-series chart + P50/P95/P99 latency), and **OpenAPI** (+ Scalar UI).
- **MCP Integration**: Streamable HTTP endpoint at `POST /mcp` for AI coding agents (`list_resources`, `get_console_logs`, `get_structured_logs`, `get_traces`, `get_metrics`, `start_resource`, `stop_resource`, `restart_resource`, `run_command`).

## Quick Start

Add `nxigma-studio` to your AppHost crate:

```toml
[dependencies]
nxigma-studio = "0.2.2"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Or run the sample AppHost in this repository:

```bash
rustnx run
```

Then open `http://localhost:3000/`.

## Example AppHost

```rust
use nxigma_studio::Studio;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut studio = Studio::builder();

    let api = studio
        .add_project("api", "samples/api")
        .with_port(5100)
        .with_http_health("/health")
        .with_openapi("/openapi.json")
        .with_watch()
        .with_env("APP_GREETING", "hello from studio")
        .id();

    studio
        .add_executable("poller", "sh", &["-c", "curl -s $services__api__url/"])
        .with_reference(api);

    nxigma_studio::run(studio).await
}
```

## Workspace Layout

- `crates/core` (`nxigma-studio-core`): Fluent builder, resource model, dependency DAG validation.
- `crates/orchestrator` (`nxigma-studio-orchestrator`): Process/container lifecycle, readiness probing, file watcher, log capture.
- `crates/telemetry` (`nxigma-studio-telemetry`): OTLP/HTTP JSON collector, Prometheus parser, metrics history.
- `apps/server` (`nxigma-studio`): RustNX web server hosting REST API, SSE `/api/events`, MCP `/mcp`, and embedded dashboard.
- `apps/dashboard`: Svelte 5 + Vite + Tailwind v4 frontend.
- `apps/host` (`studio-host`): Sample AppHost binary.
- `samples/api` (`sample-api`): Sample RustNX service with `rustnx-telemetry`, `rustnx-resilience`, and `rustnx-openapi`.

## Development & Tests

```bash
cargo test --workspace
```

See [DOGFOODING.md](DOGFOODING.md) for framework feedback collected while building Studio on RustNX.
