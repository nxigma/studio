export type State = 'notstarted' | 'waiting' | 'starting' | 'running' | 'exited' | 'failed' | 'stopped'

export interface ResourceInfo {
  id: number
  name: string
  kind: 'project' | 'executable' | 'container'
  port: number | null
  url: string | null
  started_at_unix_ms: number | null
  command_line: string
  resolved_env: [string, string][]
  volumes: [string, string][]
  args: string[]
  openapi_path: string | null
  ready?: { type: 'http'; path: string } | { type: 'tcp' } | null
  references: number[]
  watch: boolean
  commands: { name: string; command: string; args: string[] }[]
  status: { state: State; code?: number | null; error?: string }
}

export interface LogLine {
  resource: string
  stream: 'stdout' | 'stderr'
  line: string
}

export interface SpanRecord {
  service: string
  trace_id: string
  span_id: string
  parent_span_id: string
  name: string
  kind: number
  start_time_unix_nano: number
  end_time_unix_nano: number
  duration_ms: number
  status_code: number
  status_message: string
  attributes: [string, string][]
}

export interface TelemetryLogRecord {
  service: string
  time_unix_nano: number
  severity_number: number
  severity: string
  body: string
  trace_id: string
  span_id: string
  attributes: [string, string][]
}

export interface MetricPoint {
  name: string
  metric_type: string
  help: string
  labels: [string, string][]
  value: number
}

export interface ServiceMetrics {
  service: string
  timestamp_ms: number
  points: MetricPoint[]
}

export type StudioEvent =
  | ({ type: 'log' } & LogLine)
  | { type: 'status'; resource: string; status: ResourceInfo['status']; started_at_unix_ms?: number | null }
