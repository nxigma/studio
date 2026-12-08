//! In-memory ring buffer and event bus for ingested OTLP traces and logs.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

use crate::metrics::{MetricPoint, ServiceMetrics};

use crate::otlp::{
    ExportLogsServiceRequest, ExportTraceServiceRequest, attrs_to_pairs, service_name,
};

const MAX_SPANS: usize = 1000;
const MAX_LOGS: usize = 1000;
const MAX_METRIC_SNAPSHOTS: usize = 120; // ~6 minutes at 3s scrape interval

#[derive(Debug, Clone, Serialize)]
pub struct SpanRecord {
    pub service: String,
    pub trace_id: String,
    pub span_id: String,
    pub parent_span_id: String,
    pub name: String,
    pub kind: u32,
    pub start_time_unix_nano: u64,
    pub end_time_unix_nano: u64,
    pub duration_ms: f64,
    pub status_code: u32,
    pub status_message: String,
    pub attributes: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TelemetryLogRecord {
    pub service: String,
    pub time_unix_nano: u64,
    pub severity_number: u32,
    pub severity: String,
    pub body: String,
    pub trace_id: String,
    pub span_id: String,
    pub attributes: Vec<(String, String)>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RustnxSpan {
    pub trace_id: String,
    pub span_id: String,
    pub parent_span_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub level: String,
    #[serde(default)]
    pub start_unix_ms: u64,
    #[serde(default)]
    pub duration_ms: f64,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TelemetryEvent {
    Trace(SpanRecord),
    OtelLog(TelemetryLogRecord),
    Metrics(ServiceMetrics),
}

struct Buffers {
    spans: VecDeque<SpanRecord>,
    logs: VecDeque<TelemetryLogRecord>,
    metrics: BTreeMap<String, VecDeque<ServiceMetrics>>,
}

pub struct TelemetryStore {
    buffers: Mutex<Buffers>,
    events: broadcast::Sender<TelemetryEvent>,
}

impl Default for TelemetryStore {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryStore {
    pub fn new() -> Self {
        Self {
            buffers: Mutex::new(Buffers {
                spans: VecDeque::new(),
                logs: VecDeque::new(),
                metrics: BTreeMap::new(),
            }),
            events: broadcast::channel(1024).0,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TelemetryEvent> {
        self.events.subscribe()
    }

    pub fn traces(&self) -> Vec<SpanRecord> {
        self.buffers.lock().unwrap().spans.iter().cloned().collect()
    }

    pub fn logs(&self) -> Vec<TelemetryLogRecord> {
        self.buffers.lock().unwrap().logs.iter().cloned().collect()
    }

    pub fn metrics(&self) -> Vec<ServiceMetrics> {
        self.buffers
            .lock()
            .unwrap()
            .metrics
            .values()
            .filter_map(|q| q.back().cloned())
            .collect()
    }

    pub fn metrics_history(&self) -> Vec<ServiceMetrics> {
        self.buffers
            .lock()
            .unwrap()
            .metrics
            .values()
            .flat_map(|q| q.iter().cloned())
            .collect()
    }

    pub fn clear(&self) {
        let mut b = self.buffers.lock().unwrap();
        b.spans.clear();
        b.logs.clear();
        b.metrics.clear();
    }

    pub fn ingest_traces(&self, req: ExportTraceServiceRequest) -> usize {
        let mut incoming = Vec::new();
        for rs in req.resource_spans {
            let service = service_name(rs.resource.as_ref());
            for ss in rs.scope_spans {
                for sp in ss.spans {
                    let duration_ns = sp.end_time_unix_nano.saturating_sub(sp.start_time_unix_nano);
                    let (status_code, status_message) = sp
                        .status
                        .map(|s| (s.code, s.message))
                        .unwrap_or((0, String::new()));
                    incoming.push(SpanRecord {
                        service: service.clone(),
                        trace_id: sp.trace_id,
                        span_id: sp.span_id,
                        parent_span_id: sp.parent_span_id,
                        name: sp.name,
                        kind: sp.kind,
                        start_time_unix_nano: sp.start_time_unix_nano,
                        end_time_unix_nano: sp.end_time_unix_nano,
                        duration_ms: duration_ns as f64 / 1_000_000.0,
                        status_code,
                        status_message,
                        attributes: attrs_to_pairs(&sp.attributes),
                    });
                }
            }
        }

        let count = incoming.len();
        {
            let mut b = self.buffers.lock().unwrap();
            for rec in &incoming {
                if b.spans.len() == MAX_SPANS {
                    b.spans.pop_front();
                }
                b.spans.push_back(rec.clone());
            }
        }
        for rec in incoming {
            let _ = self.events.send(TelemetryEvent::Trace(rec));
        }
        count
    }

    pub fn ingest_logs(&self, req: ExportLogsServiceRequest) -> usize {
        let mut incoming = Vec::new();
        for rl in req.resource_logs {
            let service = service_name(rl.resource.as_ref());
            for sl in rl.scope_logs {
                for lr in sl.log_records {
                    let severity = if !lr.severity_text.is_empty() {
                        lr.severity_text
                    } else {
                        severity_label(lr.severity_number).to_owned()
                    };
                    let body = lr.body.as_ref().map(|b| b.as_display_string()).unwrap_or_default();
                    incoming.push(TelemetryLogRecord {
                        service: service.clone(),
                        time_unix_nano: lr.time_unix_nano,
                        severity_number: lr.severity_number,
                        severity,
                        body,
                        trace_id: lr.trace_id,
                        span_id: lr.span_id,
                        attributes: attrs_to_pairs(&lr.attributes),
                    });
                }
            }
        }

        let count = incoming.len();
        {
            let mut b = self.buffers.lock().unwrap();
            for rec in &incoming {
                if b.logs.len() == MAX_LOGS {
                    b.logs.pop_front();
                }
                b.logs.push_back(rec.clone());
            }
        }
        for rec in incoming {
            let _ = self.events.send(TelemetryEvent::OtelLog(rec));
        }
        count
    }

    /// Records a span streamed from a `rustnx-telemetry` (`/_rustnx/telemetry`) resource.
    pub fn ingest_rustnx_span(&self, service: &str, sp: RustnxSpan) {
        let start_ns = sp.start_unix_ms.saturating_mul(1_000_000);
        let dur_ns = (sp.duration_ms * 1_000_000.0) as u64;
        let mut attrs: Vec<(String, String)> = sp.attributes.into_iter().collect();
        if !sp.target.is_empty() {
            attrs.push(("target".into(), sp.target));
        }
        if !sp.level.is_empty() {
            attrs.push(("level".into(), sp.level));
        }

        let rec = SpanRecord {
            service: service.to_owned(),
            trace_id: sp.trace_id,
            span_id: sp.span_id,
            parent_span_id: sp.parent_span_id.unwrap_or_default(),
            name: sp.name,
            kind: 2, // server span
            start_time_unix_nano: start_ns,
            end_time_unix_nano: start_ns.saturating_add(dur_ns),
            duration_ms: sp.duration_ms,
            status_code: 1,
            status_message: String::new(),
            attributes: attrs,
        };
        {
            let mut b = self.buffers.lock().unwrap();
            if b.spans.len() == MAX_SPANS {
                b.spans.pop_front();
            }
            b.spans.push_back(rec.clone());
        }
        let _ = self.events.send(TelemetryEvent::Trace(rec));
    }

    /// Updates the latest scraped Prometheus metrics for a service and notifies subscribers.
    pub fn update_metrics(&self, service: &str, points: Vec<MetricPoint>) {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        let snap = ServiceMetrics { service: service.to_owned(), timestamp_ms, points };
        {
            let mut b = self.buffers.lock().unwrap();
            let q = b.metrics.entry(service.to_owned()).or_default();
            if q.len() == MAX_METRIC_SNAPSHOTS {
                q.pop_front();
            }
            q.push_back(snap.clone());
        }
        let _ = self.events.send(TelemetryEvent::Metrics(snap));
    }
}

fn severity_label(num: u32) -> &'static str {
    match num {
        1..=4 => "TRACE",
        5..=8 => "DEBUG",
        9..=12 => "INFO",
        13..=16 => "WARN",
        17..=20 => "ERROR",
        21..=24 => "FATAL",
        _ => "UNSPECIFIED",
    }
}
