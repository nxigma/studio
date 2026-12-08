<script lang="ts">
  import { LineChart, Table2, Trash2 } from '@lucide/svelte'
  import { formatMs, histogramQuantileMs, summarizePrometheusLatency, totalRequests } from './latency'
  import { studio } from './studio.svelte'
  import type { ServiceMetrics } from './types'

  interface Instrument {
    family: string
    metricType: string
    help: string
  }

  let viewMode = $state<'graph' | 'table'>('graph')
  let selectedInstrument = $state<string | null>(null)

  let filteredLatest = $derived(
    studio.selected
      ? studio.metrics.filter((m) => m.service === studio.selected)
      : studio.metrics,
  )

  let targetService = $derived(
    studio.selected ?? filteredLatest[0]?.service ?? null,
  )

  let serviceSnapshots = $derived(
    targetService
      ? studio.metricsHistory.filter((s) => s.service === targetService)
      : [],
  )

  let instruments = $derived.by((): Instrument[] => {
    const svc = filteredLatest.find((m) => m.service === targetService)
    if (!svc) return []
    const map = new Map<string, Instrument>()
    for (const p of svc.points) {
      const family = p.name
        .replace(/_bucket$/, '')
        .replace(/_sum$/, '')
        .replace(/_count$/, '')
      if (!map.has(family)) {
        map.set(family, { family, metricType: p.metric_type, help: p.help })
      }
    }
    return [...map.values()]
  })

  let activeInstrument = $derived(
    instruments.find((i) => i.family === selectedInstrument) ??
      instruments.find((i) => i.metricType === 'histogram') ??
      instruments[0] ??
      null,
  )

  // Build time-series points for the active instrument.
  let chartData = $derived.by(() => {
    if (!activeInstrument || serviceSnapshots.length === 0) {
      return { series: [] as { label: string; color: string; values: number[] }[], times: [] as number[], maxY: 1, unit: '' }
    }

    const times = serviceSnapshots.map((s) => s.timestamp_ms)
    if (activeInstrument.metricType === 'histogram') {
      const bucketName = `${activeInstrument.family}_bucket`
      const p50: number[] = []
      const p95: number[] = []
      const p99: number[] = []

      for (const snap of serviceSnapshots) {
        const buckets: { le: number; count: number }[] = []
        for (const p of snap.points) {
          if (p.name !== bucketName) continue
          const leStr = p.labels.find(([k]) => k === 'le')?.[1]
          if (!leStr) continue
          const le = leStr === '+Inf' ? Infinity : Number(leStr)
          if (!Number.isNaN(le)) buckets.push({ le, count: p.value })
        }
        p50.push(histogramQuantileMs(buckets, 0.5) ?? 0)
        p95.push(histogramQuantileMs(buckets, 0.95) ?? 0)
        p99.push(histogramQuantileMs(buckets, 0.99) ?? 0)
      }
      const maxY = Math.max(1, ...p99)
      return {
        series: [
          { label: 'P50 ms', color: '#0a84ff', values: p50 },
          { label: 'P95 ms', color: '#ff9f0a', values: p95 },
          { label: 'P99 ms', color: '#30d158', values: p99 },
        ],
        times,
        maxY,
        unit: 'ms',
      }
    }

    const values = serviceSnapshots.map((snap) => {
      const pts = snap.points.filter((p) => p.name === activeInstrument!.family)
      return pts.reduce((sum, p) => sum + p.value, 0)
    })
    const maxY = Math.max(1, ...values)
    return {
      series: [{ label: activeInstrument.family, color: '#0a84ff', values }],
      times,
      maxY,
      unit: '',
    }
  })

  const W = 680
  const H = 220
  const PAD_L = 46
  const PAD_R = 16
  const PAD_T = 14
  const PAD_B = 26

  function toPath(values: number[], maxY: number): { line: string; area: string } {
    if (values.length === 0) return { line: '', area: '' }
    const plotW = W - PAD_L - PAD_R
    const plotH = H - PAD_T - PAD_B
    const pts = values.map((v, i) => {
      const x = PAD_L + (values.length === 1 ? plotW / 2 : (i / (values.length - 1)) * plotW)
      const y = PAD_T + plotH - (v / maxY) * plotH
      return [x, y] as const
    })
    const line = pts.map(([x, y], i) => `${i === 0 ? 'M' : 'L'} ${x.toFixed(1)} ${y.toFixed(1)}`).join(' ')
    const baseY = PAD_T + plotH
    const area = `${line} L ${pts[pts.length - 1][0].toFixed(1)} ${baseY} L ${pts[0][0].toFixed(1)} ${baseY} Z`
    return { line, area }
  }

  let latencyCards = $derived(summarizePrometheusLatency(filteredLatest))
  let totalPoints = $derived(filteredLatest.reduce((n, m) => n + m.points.length, 0))
</script>

<div class="flex items-center justify-between gap-2 border-b border-(--border) px-3.5 py-2 text-(--text-dim)">
  <div class="flex items-center gap-2">
    <span class="text-[12px] font-medium">{studio.selected ?? 'All services'} ({totalPoints} points)</span>
    <div class="inline-flex rounded-lg border border-(--border) bg-(--surface-muted) p-0.5">
      <button
        class="inline-flex cursor-pointer items-center gap-1 rounded-md border-none px-2 py-0.5 text-[11.5px] font-medium"
        style={viewMode === 'graph' ? 'background: var(--surface-solid); color: var(--text);' : 'background: transparent; color: var(--text-dim);'}
        onclick={() => (viewMode = 'graph')}
      >
        <LineChart size={12} /> Graph
      </button>
      <button
        class="inline-flex cursor-pointer items-center gap-1 rounded-md border-none px-2 py-0.5 text-[11.5px] font-medium"
        style={viewMode === 'table' ? 'background: var(--surface-solid); color: var(--text);' : 'background: transparent; color: var(--text-dim);'}
        onclick={() => (viewMode = 'table')}
      >
        <Table2 size={12} /> Table
      </button>
    </div>
  </div>
  <button class="apple-btn" onclick={() => studio.clearOtel()}><Trash2 size={12} /> Clear</button>
</div>

{#if latencyCards.length > 0}
  <div class="flex flex-wrap gap-2.5 border-b border-(--border) px-3.5 py-2.5">
    {#each latencyCards as c}
      {@const svc = filteredLatest.find((m) => m.service === c.service)}
      {@const reqs = svc ? totalRequests(svc.points) : null}
      <div class="min-w-[235px] rounded-xl border border-(--border) bg-(--surface-solid) px-3.5 py-2.5 shadow-xs">
        <div class="mb-1.5 flex items-center justify-between text-[12.5px]">
          <strong class="font-semibold">{c.service}</strong>
          <span class="tabular text-[11.5px] text-(--text-dim)">{reqs ?? c.count} reqs</span>
        </div>
        <div class="flex gap-5">
          <div class="flex flex-col">
            <span class="text-[10.5px] text-(--text-dim)">P50</span>
            <span class="mono tabular font-semibold">{formatMs(c.p50Ms)}</span>
          </div>
          <div class="flex flex-col">
            <span class="text-[10.5px] text-(--text-dim)">P95</span>
            <span class="mono tabular font-semibold">{formatMs(c.p95Ms)}</span>
          </div>
          <div class="flex flex-col">
            <span class="text-[10.5px] text-(--text-dim)">P99</span>
            <span class="mono tabular font-semibold">{formatMs(c.p99Ms)}</span>
          </div>
        </div>
      </div>
    {/each}
  </div>
{/if}

{#if viewMode === 'graph'}
  <div class="grid min-h-0 flex-1 grid-cols-[260px_1fr]">
    <aside class="overflow-auto border-r border-(--border) py-2">
      <div class="px-3 pb-1.5 text-[11px] font-semibold tracking-wide text-(--text-dim) uppercase">
        Instruments {targetService ? `· ${targetService}` : ''}
      </div>
      {#each instruments as inst (inst.family)}
        <button
          class="flex w-full cursor-pointer items-center justify-between border-none px-3 py-2 text-left text-[12.5px] transition-colors hover:bg-(--surface-muted)/60"
          style={activeInstrument?.family === inst.family ? 'background: var(--surface-muted); font-weight: 600;' : 'background: transparent;'}
          onclick={() => (selectedInstrument = inst.family)}
        >
          <span class="mono truncate">{inst.family}</span>
          <span class="text-[10.5px] text-(--text-dim)">{inst.metricType}</span>
        </button>
      {:else}
        <div class="px-3 py-6 text-center text-[12px] text-(--text-dim)">No instruments yet.</div>
      {/each}
    </aside>

    <div class="flex flex-col overflow-auto p-4">
      {#if activeInstrument}
        <div class="mb-3">
          <h2 class="m-0 text-[16px] font-semibold">{activeInstrument.family}</h2>
          {#if activeInstrument.help}
            <p class="m-0 mt-0.5 text-[12px] text-(--text-dim)">{activeInstrument.help}</p>
          {/if}
        </div>

        <div class="rounded-xl border border-(--border) bg-(--surface-solid) p-3">
          <svg viewBox="0 0 {W} {H}" class="h-auto w-full max-w-[760px]">
            {#each [0, 0.25, 0.5, 0.75, 1] as frac}
              {@const y = PAD_T + (H - PAD_T - PAD_B) * (1 - frac)}
              <line x1={PAD_L} y1={y} x2={W - PAD_R} y2={y} stroke="var(--border)" stroke-width="1" />
              <text x={PAD_L - 6} y={y + 3} text-anchor="end" fill="var(--text-dim)" font-size="10" class="mono tabular">
                {(chartData.maxY * frac).toFixed(chartData.maxY < 10 ? 1 : 0)}
              </text>
            {/each}

            {#each chartData.series as s}
              {@const p = toPath(s.values, chartData.maxY)}
              <path d={p.area} fill={s.color} fill-opacity="0.14" />
              <path d={p.line} fill="none" stroke={s.color} stroke-width="2" />
            {/each}

            {#if chartData.times.length > 0}
              <text x={PAD_L} y={H - 6} fill="var(--text-dim)" font-size="10" class="mono">
                {new Date(chartData.times[0]).toLocaleTimeString()}
              </text>
              <text x={W - PAD_R} y={H - 6} text-anchor="end" fill="var(--text-dim)" font-size="10" class="mono">
                {new Date(chartData.times[chartData.times.length - 1]).toLocaleTimeString()}
              </text>
            {/if}
          </svg>

          <div class="mt-2 flex flex-wrap gap-4 px-2 text-[12px]">
            {#each chartData.series as s}
              <div class="inline-flex items-center gap-1.5">
                <span class="inline-block h-2 w-4 rounded-full" style="background: {s.color};"></span>
                <span>{s.label}</span>
              </div>
            {/each}
          </div>
        </div>
      {:else}
        <div class="py-12 text-center text-(--text-dim)">No metrics scraped yet. Expose GET /metrics on a resource.</div>
      {/if}
    </div>
  </div>
{:else}
  <div class="flex-1 overflow-auto">
    <table class="w-full border-collapse">
      <thead>
        <tr class="border-b border-(--border) text-left text-[11.5px] font-medium text-(--text-dim)">
          <th class="px-3 py-2">Service</th>
          <th class="px-3 py-2">Metric</th>
          <th class="px-3 py-2">Type</th>
          <th class="px-3 py-2">Labels</th>
          <th class="px-3 py-2">Value</th>
        </tr>
      </thead>
      <tbody>
        {#each filteredLatest as svc}
          {#each svc.points as p}
            <tr class="border-b border-(--border)">
              <td class="px-3 py-1.5">{svc.service}</td>
              <td class="mono px-3 py-1.5" title={p.help}>{p.name}</td>
              <td class="px-3 py-1.5">
                <span class="rounded-md px-1.5 py-0.5 text-[11px] font-medium" style="background: var(--info-bg); color: var(--info-fg);">
                  {p.metric_type}
                </span>
              </td>
              <td class="mono px-3 py-1.5 text-(--text-dim)">
                {p.labels.map(([k, v]) => `${k}=${v}`).join(', ') || '-'}
              </td>
              <td class="mono tabular px-3 py-1.5 font-semibold">{p.value}</td>
            </tr>
          {/each}
        {:else}
          <tr><td colspan="5" class="px-3 py-8 text-center text-(--text-dim)">No metrics scraped yet. Expose GET /metrics on a resource.</td></tr>
        {/each}
      </tbody>
    </table>
  </div>
{/if}
