//! studio-core: application model (Aspire-style) for RustNX Studio.
//!
//! - [`resource`]: plain data (`Resource`, `ResourceKind`, `ReadyCheck`)
//! - [`builder`]: fluent API to describe an application
//! - [`graph`]: dependency ordering
//! - [`model`]: the validated, immutable [`StudioModel`]
//!
//! ```
//! use nxigma_studio_core::Studio;
//!
//! let mut b = Studio::builder();
//! let db = b.add_container("db", "postgres:16").with_port(5432).id();
//! b.add_project("api", "apps/api").with_reference(db);
//! let model = b.build().unwrap();
//! assert_eq!(model.start_order()[0].name, "db");
//! ```

mod builder;
mod error;
mod graph;
mod model;
mod resource;

pub use builder::{ResourceBuilder, Studio, StudioBuilder};
pub use error::ModelError;
pub use model::StudioModel;
pub use resource::{
    CustomCommand, DEFAULT_READY_TIMEOUT, ReadyCheck, Resource, ResourceId, ResourceKind,
};
