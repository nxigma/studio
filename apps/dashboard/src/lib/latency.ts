import type { MetricPoint, ServiceMetrics } from './types'

export interface LatencySummary {
  service: string
  count: number
  p50Ms: number | null
  p95Ms: number | null
  p99Ms: number | null
}

/**
 * Standard Prometheus `histogram_quantile` linear interpolation across `_bucket` labels,
 * returning milliseconds (Prometheus HTTP histograms are recorded in seconds).
 */
export function histogramQuantileMs(buckets: { le: number; count: number }[], q: number): number | null {
  if (buckets.length === 0) return null
  const sorted = [...buckets].sort((a, b) => a.le - b.le)
  const total = sorted[sorted.length - 1].count
  if (total <= 0) return null

  const rank = q * total
  let prevBound = 0
  let prevCount = 0

  for (const b of sorted) {
    if (!Number.isFinite(b.le)) {
      // `+Inf` bucket: cannot interpolate linearly to infinity, return upper finite bound.
      return prevBound * 1000
    }
    if (b.count >= rank) {
      const bucketCount = b.count - prevCount
      const frac = bucketCount > 0 ? (rank - prevCount) / bucketCount : 0
      return (prevBound + (b.le - prevBound) * frac) * 1000
    }
    prevBound = b.le
    prevCount = b.count
  }
  return prevBound * 1000
}

/** Extracts `http_request_duration_seconds_bucket` percentiles per service. */
export function summarizePrometheusLatency(services: ServiceMetrics[]): LatencySummary[] {
  const summaries: LatencySummary[] = []
  for (const svc of services) {
    const buckets: { le: number; count: number }[] = []
    for (const p of svc.points) {
      if (!p.name.endsWith('_duration_seconds_bucket')) continue
      const leStr = p.labels.find(([k]) => k === 'le')?.[1]
      if (!leStr) continue
      const le = leStr === '+Inf' ? Infinity : Number(leStr)
      if (!Number.isNaN(le)) buckets.push({ le, count: p.value })
    }
    if (buckets.length === 0) continue

    const inf = buckets.find((b) => !Number.isFinite(b.le))
    const count = inf ? inf.count : Math.max(...buckets.map((b) => b.count))
    summaries.push({
      service: svc.service,
      count,
      p50Ms: histogramQuantileMs(buckets, 0.5),
      p95Ms: histogramQuantileMs(buckets, 0.95),
      p99Ms: histogramQuantileMs(buckets, 0.99),
    })
  }
  return summaries
}

/** Exact nearest-rank percentile from raw span durations (ms). */
export function spanPercentileMs(durationsMs: number[], q: number): number | null {
  if (durationsMs.length === 0) return null
  const sorted = [...durationsMs].sort((a, b) => a - b)
  const idx = Math.min(sorted.length - 1, Math.max(0, Math.ceil(q * sorted.length) - 1))
  return sorted[idx]
}

export function formatMs(v: number | null): string {
  if (v == null) return '-'
  return v < 10 ? `${v.toFixed(2)} ms` : `${v.toFixed(1)} ms`
}

export function totalRequests(points: MetricPoint[]): number | null {
  const counters = points.filter((p) => p.name === 'http_requests_total')
  if (counters.length === 0) return null
  return counters.reduce((acc, p) => acc + p.value, 0)
}
