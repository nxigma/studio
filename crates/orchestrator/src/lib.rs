//! studio-orchestrator: runs a `StudioModel` (processes + containers),
//! tracks status and readiness, and captures logs.
//!
//! - [`Orchestrator`]: decides when resources start and stop
//! - [`Status`], [`LogLine`], [`Event`]: what observers see
//!
//! Internals: `command` (what to run), `supervisor` (watch a process),
//! `readiness` (is it ready?), `state` (shared status/log/event store).

mod command;
mod orchestrator;
mod readiness;
mod state;
mod status;
mod supervisor;
mod watcher;

pub use orchestrator::Orchestrator;
pub use status::{Event, LogLine, Status};
