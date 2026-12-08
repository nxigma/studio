# Dogfooding notes

Studio is built on RustNX (`rustnx` 0.8.1, upgraded from 0.6.2). This file records every friction point we hit so it can be turned into an issue or PR upstream.

**Status:** `open` (not reported), `reported` (issue/PR filed), `fixed` (shipped in a RustNX release), `wontfix`.

## How to add an entry

- Write what you were trying to do, what happened, and the workaround.
- Keep the workaround honest. If the workaround is ugly, say so.
- Link the upstream issue/PR once it exists.

---

## Findings

### 1. No built-in SSE or WebSocket support
- **Status:** fixed (SSE in `rustnx` 0.7.0)
- **Context:** The dashboard needs live logs and status changes (`GET /api/events`).
- **What happened (0.6.2):** RustNX had no SSE helper, so we formatted `event:`/`data:` frames by hand on `Results::stream`.
- **Resolution (0.7.0):** `Results::sse` + `SseEvent::json` + `.with_keep_alive(...)` + `.with_cancellation(token)` in [apps/server/src/events.rs](apps/server/src/events.rs) handles framing, headers, and keep-alives cleanly.
- **Note:** `Results::sse_from_broadcast` requires `T: IntoSseEvent` on the channel's item type. Because `studio_orchestrator::Event` lives in a framework-agnostic crate, orphan rules prevent implementing `IntoSseEvent` for it in `studio-server`; using `Results::sse` with `futures_util::stream::unfold` works well instead.

### 2. `Results::stream` can only set `Content-Type`
- **Status:** fixed for SSE (in `rustnx` 0.7.0)
- **Context:** Same SSE endpoint.
- **Resolution (0.7.0):** `Results::sse` automatically sets `text/event-stream; charset=utf-8`, `Cache-Control: no-cache`, and `X-Accel-Buffering: no`.

### 3. `Results::json` and `Results::text` have different return types
- **Status:** open (roadmap; by-design split between fallible and infallible responses)
- **Context:** A handler that returns JSON on success and 404 on missing resources.
- **What happened:** `Results::json` returns `WebResult<WebResponse>` while `Results::text` / `Results::status` / `Results::not_found` return `WebResponse`.
- **Workaround / Convention:** Declare handlers as `-> WebResult<WebResponse>` and return `Err(WebError::NotFound(...))` on the error branch, with `Ok(Results::status(...))` for infallible success responses (see [apps/server/src/api.rs](apps/server/src/api.rs)).

### 4. No `From<Infallible>` for `WebError`
- **Status:** fixed (in `rustnx` 0.7.0)
- **Context:** Streaming bodies. `Results::stream` requires `E: Into<WebError>`.

### 5. Startup errors are printed with `Debug` formatting
- **Status:** fixed (in `rustnx` 0.7.0)
- **Context:** Bind failures on startup.

### 6. Shared state via DI (`FromServices`)
- **Status:** fixed on our side (not a RustNX problem)
- **Context:** Handlers need the `Orchestrator`.
- **What happened:** Using `builder.services().add_singleton(...)` plus `FromServices<Orchestrator>` keeps handlers as plain `async fn`s.
- **Small remaining nit (resolved in 0.8.0):** `add_instance(value)` now exists on `ServiceCollection` (used in `apps/server/src/lib.rs`).

### 7. No static file or embedded asset serving
- **Status:** fixed (in `rustnx` 0.7.0)
- **Context:** The dashboard is a Vite + Svelte SPA built to `apps/dashboard/dist`.
- **Resolution (0.7.0):** Enabled `rustnx` feature `rust-embed` and replaced the manual handlers with `app.map_assets("/", Assets)?` in [apps/server/src/assets.rs](apps/server/src/assets.rs).
- **Note:** Sufficient for Studio now. ETag/304 and automatic immutable cache headers for hashed assets are still on the RustNX roadmap (currently `Asset::with_cache_control` can be used per asset in a custom `AssetProvider` if needed).

### 8. Handler return types are inconsistent across helpers
- **Status:** open (same root cause as #3)
- **Context:** Writing `async fn` handlers.
- **Resolution on our side:** Standardized all API handlers on `WebResult<WebResponse>` with `Err(WebError::NotFound(...))` so error branches don't mix `Results::not_found` with `WebResult`.

### 9. Open SSE connections stall graceful shutdown
- **Status:** fixed (in `rustnx` 0.7.0)
- **Context:** Ctrl+C on the host while a client (browser or `curl -N`) is connected to `/api/events`.
- **Resolution (0.7.0):** Extracted `token: CancellationToken` in the SSE handler and chained `.with_cancellation(token)`. Verified live: `SIGINT` now shuts down cleanly without waiting for the 10s `shutdown_drain_timeout`.

### 10. `WebApplication::builder().try_build()` initializes a global `tracing` subscriber before user code can attach `TelemetryLayer`
- **Status:** fixed (in `rustnx` 0.8.1)
- **Context:** Integrating `rustnx-telemetry` in `samples/api`.
- **What happened (0.8.0):** `try_build()` called `try_init()` before user code could attach `store.layer()`, causing `SetGlobalDefaultError` if `.init()` was called afterwards.
- **Resolution (0.8.1):** `add_telemetry(...)` now registers `store.layer()` automatically via `ServiceCollection::add_tracing_layer(...)`, so `samples/api` no longer needs manual `tracing-subscriber` setup.

---

## Things to try next (not findings yet)

- Use `rustnx run` / `rustnx watch run` instead of plain `cargo run` for the server, and for `Project` resources in the orchestrator.
- Use `rustnx graph --json` for dependency ordering instead of our own Kahn implementation in `studio-core`.
- Expose Studio's own `/api/health` through `rustnx-health-checks` (tags, liveness vs readiness) instead of the hand-written handler. Resource readiness itself is done in `studio-orchestrator` (TCP/HTTP probes), not with this crate, because it checks other processes.
