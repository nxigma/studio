//! Embedded Svelte dashboard SPA (`apps/dashboard/dist`).

use rust_embed::RustEmbed;
use rustnx::web::{WebApplication, WebResult};

/// Built Vite output (`npm run build` in `apps/dashboard`).
/// Bundled inside the crate so `cargo publish` ships the UI without requiring Node.js.
#[derive(RustEmbed)]
#[folder = "dist"]
#[allow_missing = true]
struct Assets;

pub(crate) fn map_routes(app: &mut WebApplication) -> WebResult<()> {
    // Registered after API routes so `/api/*` takes precedence over the wildcard.
    app.map_assets("/", Assets)?;
    Ok(())
}
