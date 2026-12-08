//! Public value types: resource status, log lines and live events.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Status {
    NotStarted,
    /// Waiting for dependencies to become ready.
    Waiting,
    /// Spawned; waiting for its readiness check to pass.
    Starting,
    /// Ready.
    Running,
    Exited { code: Option<i32> },
    Failed { error: String },
    Stopped,
}

impl Status {
    /// Process is alive or about to be (counts as "in flight").
    pub(crate) fn is_active(&self) -> bool {
        matches!(self, Status::Waiting | Status::Starting | Status::Running)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct LogLine {
    pub resource: String,
    pub stream: &'static str, // "stdout" | "stderr"
    pub line: String,
}

/// Live event pushed to subscribers (e.g. the dashboard over SSE).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Log(LogLine),
    Status {
        resource: String,
        status: Status,
        started_at_unix_ms: Option<u64>,
    },
}
