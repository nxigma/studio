use nxigma_studio_telemetry::TelemetryStore;
use nxigma_studio_telemetry::otlp::{ExportLogsServiceRequest, ExportTraceServiceRequest};

#[test]
fn ingests_otlp_traces_with_string_timestamps() {
    let payload = r#"{
        "resourceSpans": [{
            "resource": {
                "attributes": [
                    { "key": "service.name", "value": { "stringValue": "orders-api" } }
                ]
            },
            "scopeSpans": [{
                "spans": [{
                    "traceId": "4bf92f3577b34da6a3ce929d0e0e4736",
                    "spanId": "00f067aa0ba902b7",
                    "name": "GET /orders",
                    "kind": 2,
                    "startTimeUnixNano": "1700000000000000000",
                    "endTimeUnixNano": "1700000000012500000",
                    "attributes": [
                        { "key": "http.status_code", "value": { "intValue": "200" } }
                    ],
                    "status": { "code": 1 }
                }]
            }]
        }]
    }"#;

    let req: ExportTraceServiceRequest = serde_json::from_str(payload).unwrap();
    let store = TelemetryStore::new();
    let mut rx = store.subscribe();
    assert_eq!(store.ingest_traces(req), 1);

    let traces = store.traces();
    assert_eq!(traces.len(), 1);
    assert_eq!(traces[0].service, "orders-api");
    assert_eq!(traces[0].name, "GET /orders");
    assert!((traces[0].duration_ms - 12.5).abs() < 0.001);
    assert_eq!(traces[0].attributes, vec![("http.status_code".into(), "200".into())]);
    assert!(rx.try_recv().is_ok());
}

#[test]
fn ingests_otlp_logs_and_maps_severity() {
    let payload = r#"{
        "resourceLogs": [{
            "resource": {
                "attributes": [
                    { "key": "service.name", "value": { "stringValue": "worker" } }
                ]
            },
            "scopeLogs": [{
                "logRecords": [{
                    "timeUnixNano": 1700000000000000000,
                    "severityNumber": 17,
                    "body": { "stringValue": "connection refused" },
                    "traceId": "abc",
                    "spanId": "def"
                }]
            }]
        }]
    }"#;

    let req: ExportLogsServiceRequest = serde_json::from_str(payload).unwrap();
    let store = TelemetryStore::new();
    assert_eq!(store.ingest_logs(req), 1);

    let logs = store.logs();
    assert_eq!(logs[0].service, "worker");
    assert_eq!(logs[0].severity, "ERROR");
    assert_eq!(logs[0].body, "connection refused");
}
