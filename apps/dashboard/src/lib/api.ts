import { confirmDialog } from './confirm.svelte'
import { toast } from './toast.svelte'
import type { LogLine, ResourceInfo, ServiceMetrics, SpanRecord, TelemetryLogRecord } from './types'

const json = async <T>(path: string): Promise<T> => {
  const res = await fetch(path)
  if (!res.ok) {
    const body = await res.json().catch(() => null)
    throw new Error(body?.detail || `${path}: ${res.status}`)
  }
  return res.json()
}

export const getHealth = () => json<{ status: string; version: string }>('/api/health')
export const listResources = () => json<ResourceInfo[]>('/api/resources')
export const getLogs = (name: string) =>
  json<LogLine[]>(`/api/resources/${encodeURIComponent(name)}/logs`)
export const getOpenApi = (name: string) =>
  json<Record<string, any>>(`/api/resources/${encodeURIComponent(name)}/openapi`)
export const getTraces = () => json<SpanRecord[]>('/api/telemetry/traces')
export const getOtelLogs = () => json<TelemetryLogRecord[]>('/api/telemetry/logs')
export const getMetrics = () => json<ServiceMetrics[]>('/api/telemetry/metrics')
export const getMetricsHistory = () => json<ServiceMetrics[]>('/api/telemetry/metrics/history')
export const clearTelemetry = () => fetch('/api/telemetry', { method: 'DELETE' })

export async function post(path: string): Promise<boolean> {
  const res = await fetch(path, { method: 'POST' })
  if (!res.ok) {
    toast.push(`Action failed (${res.status})`, 'error')
    return false
  }
  return true
}

export async function startResource(name: string) {
  if (await post(`/api/resources/${encodeURIComponent(name)}/start`)) {
    toast.push(`Starting ${name}…`, 'info')
  }
}

export async function stopResource(name: string) {
  const ok = await confirmDialog.ask({
    title: `Stop ${name}?`,
    detail: 'This will terminate the running process or container.',
    confirmLabel: 'Stop',
    danger: true,
  })
  if (!ok) return
  if (await post(`/api/resources/${encodeURIComponent(name)}/stop`)) {
    toast.push(`Stopped ${name}`, 'success')
  }
}

export async function restartResource(name: string) {
  if (await post(`/api/resources/${encodeURIComponent(name)}/restart`)) {
    toast.push(`Restarting ${name}…`, 'info')
  }
}

export async function runCommand(name: string, cmd: string) {
  if (await post(`/api/resources/${encodeURIComponent(name)}/commands/${encodeURIComponent(cmd)}`)) {
    toast.push(`Running '${cmd}' on ${name}…`, 'info')
  }
}

export async function startAll() {
  if (await post('/api/start')) {
    toast.push('Starting all resources…', 'info')
  }
}

export async function stopAll() {
  const ok = await confirmDialog.ask({
    title: 'Stop all resources?',
    detail: 'Every running process and container in this workspace will be stopped.',
    confirmLabel: 'Stop all',
    danger: true,
  })
  if (!ok) return
  if (await post('/api/stop')) {
    toast.push('Stopped all resources', 'success')
  }
}
