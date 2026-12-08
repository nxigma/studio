import { clearTelemetry, getHealth, getLogs, getMetrics, getMetricsHistory, getOtelLogs, getTraces, listResources } from './api'
import { toast } from './toast.svelte'
import type {
  LogLine,
  ResourceInfo,
  ServiceMetrics,
  SpanRecord,
  StudioEvent,
  TelemetryLogRecord,
} from './types'

const MAX_LINES = 2000
const MAX_METRIC_HISTORY = 120

export type StudioPage = 'resources' | 'console' | 'structured' | 'traces' | 'metrics' | 'openapi'

/** Reactive store: navigation, resources, console logs, OTLP traces/logs/metrics, SSE. */
class Studio {
  page = $state<StudioPage>('resources')
  version = $state<string>('')
  resources = $state<ResourceInfo[]>([])
  selected = $state<string | null>(null) // null = all resources
  inspected = $state<string | null>(null) // resource shown in Details drawer
  logs = $state<LogLine[]>([])
  traces = $state<SpanRecord[]>([])
  otelLogs = $state<TelemetryLogRecord[]>([])
  metrics = $state<ServiceMetrics[]>([])
  metricsHistory = $state<ServiceMetrics[]>([])
  connection = $state<'connecting' | 'live' | 'reconnecting'>('connecting')

  #source?: EventSource

  async init() {
    const es = new EventSource('/api/events')
    this.#source = es
    es.onopen = () => (this.connection = 'live')
    es.onerror = () => (this.connection = 'reconnecting')
    es.addEventListener('log', (e) => this.#push(JSON.parse((e as MessageEvent).data)))
    es.addEventListener('status', (e) => {
      const ev = JSON.parse((e as MessageEvent).data) as StudioEvent & { type: 'status' }
      const r = this.resources.find((r) => r.name === ev.resource)
      if (r) {
        r.status = ev.status
        r.started_at_unix_ms = ev.started_at_unix_ms ?? null
      }
    })
    es.addEventListener('trace', (e) => {
      const ev = JSON.parse((e as MessageEvent).data) as { type: 'trace' } & SpanRecord
      this.traces.push(ev)
      if (this.traces.length > MAX_LINES) this.traces.splice(0, this.traces.length - MAX_LINES)
    })
    es.addEventListener('otel_log', (e) => {
      const ev = JSON.parse((e as MessageEvent).data) as { type: 'otel_log' } & TelemetryLogRecord
      this.otelLogs.push(ev)
      if (this.otelLogs.length > MAX_LINES) this.otelLogs.splice(0, this.otelLogs.length - MAX_LINES)
    })
    es.addEventListener('metrics', (e) => {
      const ev = JSON.parse((e as MessageEvent).data) as { type: 'metrics' } & ServiceMetrics
      const snap: ServiceMetrics = {
        service: ev.service,
        timestamp_ms: ev.timestamp_ms || Date.now(),
        points: ev.points,
      }
      const idx = this.metrics.findIndex((m) => m.service === ev.service)
      if (idx >= 0) this.metrics[idx] = snap
      else this.metrics.push(snap)

      this.metricsHistory.push(snap)
      if (this.metricsHistory.length > MAX_METRIC_HISTORY * 8) {
        this.metricsHistory.splice(0, this.metricsHistory.length - MAX_METRIC_HISTORY * 8)
      }
    })

    const [health, resources, traces, otelLogs, metrics, history] = await Promise.all([
      getHealth().catch(() => null),
      listResources(),
      getTraces().catch(() => []),
      getOtelLogs().catch(() => []),
      getMetrics().catch(() => []),
      getMetricsHistory().catch(() => []),
    ])
    this.version = health?.version ?? ''
    this.resources = resources
    this.traces = traces
    this.otelLogs = otelLogs
    this.metrics = metrics
    this.metricsHistory = history
    await this.#loadLogs()
  }

  close() {
    this.#source?.close()
  }

  async select(name: string | null) {
    this.selected = name
    this.logs = []
    await this.#loadLogs()
  }

  inspect(name: string | null) {
    this.inspected = this.inspected === name ? null : name
  }

  async openLogsFor(name: string, target: 'console' | 'structured' = 'console') {
    await this.select(name)
    this.page = target
  }

  clearLogs() {
    this.logs = []
    toast.push('Cleared console logs', 'info')
  }

  async clearOtel() {
    await clearTelemetry()
    this.traces = []
    this.otelLogs = []
    this.metrics = []
    this.metricsHistory = []
    toast.push('Cleared telemetry data', 'info')
  }

  #push(line: LogLine) {
    if (this.selected && line.resource !== this.selected) return
    this.logs.push(line)
    if (this.logs.length > MAX_LINES) this.logs.splice(0, this.logs.length - MAX_LINES)
  }

  async #loadLogs() {
    const names = this.selected ? [this.selected] : this.resources.map((r) => r.name)
    const batches = await Promise.all(names.map((n) => getLogs(n).catch(() => [])))
    this.logs = [...batches.flat(), ...this.logs].slice(-MAX_LINES)
  }
}

export const studio = new Studio()
