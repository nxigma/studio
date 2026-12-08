//! studio-telemetry: OTLP/HTTP JSON collector and in-memory store for RustNX Studio.

pub mod metrics;
pub mod otlp;
pub mod store;

pub use metrics::{MetricPoint, ServiceMetrics, parse_prometheus};
pub use store::{RustnxSpan, SpanRecord, TelemetryEvent, TelemetryLogRecord, TelemetryStore};
