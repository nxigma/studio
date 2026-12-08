//! Plain data describing one resource of the application.

use std::time::Duration;

use serde::Serialize;

/// Default time a resource may take to become ready (includes `cargo` compile time).
pub const DEFAULT_READY_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct ResourceId(usize);

impl ResourceId {
    pub(crate) fn new(index: usize) -> Self {
        Self(index)
    }

    /// Index into `StudioModel::resources()`.
    pub fn index(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ResourceKind {
    /// A Cargo project run with `cargo run`.
    Project { path: String },
    /// An arbitrary executable.
    Executable { command: String, args: Vec<String> },
    /// A container image.
    Container { image: String },
}

/// How Studio decides that a started resource is ready for its dependents.
/// Resources without a check are considered ready as soon as they are spawned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ReadyCheck {
    /// `GET http://127.0.0.1:<port><path>` returns a 2xx status.
    Http { path: String },
    /// A TCP connection to `127.0.0.1:<port>` succeeds.
    Tcp,
}

#[derive(Debug, Clone, Serialize)]
pub struct CustomCommand {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Resource {
    pub id: ResourceId,
    pub name: String,
    #[serde(flatten)]
    pub kind: ResourceKind,
    pub port: Option<u16>,
    pub env: Vec<(String, String)>,
    pub working_dir: Option<String>,
    pub volumes: Vec<(String, String)>,
    pub args: Vec<String>,
    pub references: Vec<ResourceId>,
    pub ready: Option<ReadyCheck>,
    #[serde(skip)]
    pub ready_timeout: Duration,
    pub watch: bool,
    pub openapi_path: Option<String>,
    #[serde(skip)]
    pub connection_string: Option<String>,
    pub commands: Vec<CustomCommand>,
}
