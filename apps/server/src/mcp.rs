//! Model Context Protocol (MCP) Streamable HTTP endpoint (`POST /mcp`).
//! Lets AI coding agents inspect live Studio resources, logs, traces, and metrics,
//! or start/stop/restart services.

use http::StatusCode;
use rustnx::web::{FromBody, FromServices, Results, WebApplication, WebResponse, WebResult};
use serde::Deserialize;
use serde_json::{Value, json};
use nxigma_studio_orchestrator::Orchestrator;
use nxigma_studio_telemetry::TelemetryStore;

#[derive(Deserialize)]
struct RpcRequest {
    #[serde(default)]
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

pub(crate) fn map_routes(app: &mut WebApplication) -> WebResult<()> {
    app.map_post("/mcp", handle_mcp)?;
    Ok(())
}

async fn handle_mcp(
    FromBody(req): FromBody<RpcRequest>,
    FromServices(o): FromServices<Orchestrator>,
    FromServices(t): FromServices<TelemetryStore>,
) -> WebResult<WebResponse> {
    // JSON-RPC notifications have no `id` and expect 202 Accepted with no body.
    let Some(id) = req.id else {
        return Ok(Results::status(StatusCode::ACCEPTED));
    };

    let reply = match req.method.as_str() {
        "initialize" => ok(
            id,
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "nxigma-studio", "version": env!("CARGO_PKG_VERSION") }
            }),
        ),
        "ping" => ok(id, json!({})),
        "tools/list" => ok(id, json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let name = req.params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = req.params.get("arguments").cloned().unwrap_or(Value::Null);
            let result = call_tool(name, &args, &o, &t).await;
            ok(id, result)
        }
        other => err(id, -32601, format!("method not found: {other}")),
    };

    Results::json(StatusCode::OK, &reply)
}

fn ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn err(id: Value, code: i32, message: String) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn tool_text(text: impl Into<String>, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text.into() }],
        "isError": is_error
    })
}

async fn call_tool(name: &str, args: &Value, o: &Orchestrator, t: &TelemetryStore) -> Value {
    match name {
        "list_resources" => {
            let list: Vec<Value> = o
                .model()
                .start_order()
                .into_iter()
                .map(|r| {
                    json!({
                        "name": r.name,
                        "kind": r.kind,
                        "port": r.port,
                        "url": r.port.map(|p| format!("http://localhost:{p}")),
                        "started_at_unix_ms": o.started_at(r.id),
                        "status": o.status(r.id),
                        "commands": r.commands.iter().map(|c| &c.name).collect::<Vec<_>>(),
                    })
                })
                .collect();
            tool_text(serde_json::to_string_pretty(&list).unwrap_or_default(), false)
        }
        "get_console_logs" => {
            let Some(res) = args.get("resource").and_then(Value::as_str) else {
                return tool_text("missing required parameter: resource", true);
            };
            let Some(id) = o.find(res) else {
                return tool_text(format!("unknown resource '{res}'"), true);
            };
            let tail = args.get("tail").and_then(Value::as_u64).unwrap_or(100) as usize;
            let logs = o.logs(id);
            let slice = &logs[logs.len().saturating_sub(tail)..];
            tool_text(serde_json::to_string_pretty(slice).unwrap_or_default(), false)
        }
        "get_structured_logs" => {
            let service = args.get("service").and_then(Value::as_str);
            let tail = args.get("tail").and_then(Value::as_u64).unwrap_or(100) as usize;
            let filtered: Vec<_> = t
                .logs()
                .into_iter()
                .filter(|l| service.is_none_or(|s| l.service == s))
                .collect();
            let slice = &filtered[filtered.len().saturating_sub(tail)..];
            tool_text(serde_json::to_string_pretty(slice).unwrap_or_default(), false)
        }
        "get_traces" => {
            let service = args.get("service").and_then(Value::as_str);
            let tail = args.get("tail").and_then(Value::as_u64).unwrap_or(50) as usize;
            let filtered: Vec<_> = t
                .traces()
                .into_iter()
                .filter(|sp| service.is_none_or(|s| sp.service == s))
                .collect();
            let slice = &filtered[filtered.len().saturating_sub(tail)..];
            tool_text(serde_json::to_string_pretty(slice).unwrap_or_default(), false)
        }
        "get_metrics" => {
            let service = args.get("service").and_then(Value::as_str);
            let filtered: Vec<_> = t
                .metrics()
                .into_iter()
                .filter(|m| service.is_none_or(|s| m.service == s))
                .collect();
            tool_text(serde_json::to_string_pretty(&filtered).unwrap_or_default(), false)
        }
        "start_resource" => {
            let Some(res) = args.get("resource").and_then(Value::as_str) else {
                return tool_text("missing required parameter: resource", true);
            };
            let Some(id) = o.find(res) else {
                return tool_text(format!("unknown resource '{res}'"), true);
            };
            o.start(&o.model().resources()[id.index()]);
            tool_text(format!("starting '{res}'"), false)
        }
        "stop_resource" => {
            let Some(res) = args.get("resource").and_then(Value::as_str) else {
                return tool_text("missing required parameter: resource", true);
            };
            let Some(id) = o.find(res) else {
                return tool_text(format!("unknown resource '{res}'"), true);
            };
            o.stop(id);
            tool_text(format!("stopping '{res}'"), false)
        }
        "restart_resource" => {
            let Some(res) = args.get("resource").and_then(Value::as_str) else {
                return tool_text("missing required parameter: resource", true);
            };
            let Some(id) = o.find(res) else {
                return tool_text(format!("unknown resource '{res}'"), true);
            };
            o.restart(id).await;
            tool_text(format!("restarted '{res}'"), false)
        }
        "run_command" => {
            let Some(res) = args.get("resource").and_then(Value::as_str) else {
                return tool_text("missing required parameter: resource", true);
            };
            let Some(cmd) = args.get("command").and_then(Value::as_str) else {
                return tool_text("missing required parameter: command", true);
            };
            let Some(id) = o.find(res) else {
                return tool_text(format!("unknown resource '{res}'"), true);
            };
            match o.run_command(id, cmd) {
                Ok(()) => tool_text(format!("running '{cmd}' on '{res}'"), false),
                Err(e) => tool_text(e, true),
            }
        }
        other => tool_text(format!("unknown tool: {other}"), true),
    }
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "list_resources",
            "description": "List all Nxigma Studio resources, their kinds, URLs, and live runtime status.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "get_console_logs",
            "description": "Read recent stdout/stderr console logs for a specific resource.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "resource": { "type": "string", "description": "Resource name" },
                    "tail": { "type": "integer", "description": "Number of recent lines (default 100)" }
                },
                "required": ["resource"]
            }
        },
        {
            "name": "get_structured_logs",
            "description": "Read recent structured OTLP logs, optionally filtered by service.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "service": { "type": "string" },
                    "tail": { "type": "integer" }
                }
            }
        },
        {
            "name": "get_traces",
            "description": "Read recent distributed trace spans, optionally filtered by service.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "service": { "type": "string" },
                    "tail": { "type": "integer" }
                }
            }
        },
        {
            "name": "get_metrics",
            "description": "Read latest scraped Prometheus metrics, optionally filtered by service.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "service": { "type": "string" }
                }
            }
        },
        {
            "name": "start_resource",
            "description": "Start a Studio resource (and its dependencies).",
            "inputSchema": {
                "type": "object",
                "properties": { "resource": { "type": "string" } },
                "required": ["resource"]
            }
        },
        {
            "name": "stop_resource",
            "description": "Stop a running Studio resource.",
            "inputSchema": {
                "type": "object",
                "properties": { "resource": { "type": "string" } },
                "required": ["resource"]
            }
        },
        {
            "name": "restart_resource",
            "description": "Restart a Studio resource.",
            "inputSchema": {
                "type": "object",
                "properties": { "resource": { "type": "string" } },
                "required": ["resource"]
            }
        },
        {
            "name": "run_command",
            "description": "Run a custom command registered on a resource.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "resource": { "type": "string" },
                    "command": { "type": "string" }
                },
                "required": ["resource", "command"]
            }
        }
    ])
}
