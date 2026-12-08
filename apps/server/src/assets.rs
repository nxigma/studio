//! Embedded Svelte dashboard SPA (`apps/dashboard/dist`).

use rust_embed::RustEmbed;
use rustnx::web::{WebApplication, WebResult};

/// Built Vite output (`npm run build` in `apps/dashboard`).
/// Read from disk in debug builds, embedded into the binary in release builds.
#[derive(RustEmbed)]
#[folder = "../dashboard/dist"]
#[allow_missing = true]
struct Assets;

pub(crate) fn map_routes(app: &mut WebApplication) -> WebResult<()> {
    // Registered after API routes so `/api/*` takes precedence over the wildcard.
    app.map_assets("/", Assets)?;
    Ok(())
}
