<script lang="ts">
  import { ChevronDown, ChevronRight, Terminal, Trash2 } from '@lucide/svelte'
  import { formatMs, spanPercentileMs } from './latency'
  import { studio } from './studio.svelte'
  import type { SpanRecord } from './types'

  interface TraceGroup {
    traceId: string
    name: string
    services: string[]
    startNs: number
    endNs: number
    durationMs: number
    depth: number
    hasError: boolean
    spans: SpanRecord[]
  }

  interface WaterfallRow {
    span: SpanRecord
    depth: number
    hasChildren: boolean
    leftPct: number
    widthPct: number
  }

  const PALETTE = ['#0a84ff', '#30d158', '#ff9f0a', '#bf5af2', '#64d2ff', '#ff375f']

  function serviceColor(name: string): string {
    let h = 0
    for (let i = 0; i < name.length; i++) h = (h * 31 + name.charCodeAt(i)) | 0
    return PALETTE[Math.abs(h) % PALETTE.length]
  }

  let selectedTraceId = $state<string | null>(null)
  let selectedSpan = $state<SpanRecord | null>(null)
  let spanFilter = $state('')
  let collapsed = $state<Set<string>>(new Set())

  let filteredSpans = $derived(
    studio.selected
      ? studio.traces.filter((s) => s.service === studio.selected)
      : studio.traces,
  )

  let traceGroups = $derived.by(() => {
    const byTrace = new Map<string, SpanRecord[]>()
    for (const sp of filteredSpans) {
      const id = sp.trace_id || sp.span_id
      const list = byTrace.get(id) ?? []
      list.push(sp)
      byTrace.set(id, list)
    }

    const groups: TraceGroup[] = []
    for (const [traceId, spans] of byTrace) {
      spans.sort((a, b) => a.start_time_unix_nano - b.start_time_unix_nano)
      const startNs = Math.min(...spans.map((s) => s.start_time_unix_nano))
      const endNs = Math.max(...spans.map((s) => s.end_time_unix_nano))
      const root = spans.find((s) => !s.parent_span_id) ?? spans[0]
      const services = [...new Set(spans.map((s) => s.service))]

      // Compute max tree depth
      const parentBySpan = new Map(spans.map((s) => [s.span_id, s.parent_span_id]))
      let maxDepth = 1
      for (const s of spans) {
        let d = 1
        let cur = s.parent_span_id
        while (cur && parentBySpan.has(cur) && d < 32) {
          d++
          cur = parentBySpan.get(cur) ?? ''
        }
        maxDepth = Math.max(maxDepth, d)
      }

      groups.push({
        traceId,
        name: root.name,
        services,
        startNs,
        endNs,
        durationMs: Math.max((endNs - startNs) / 1_000_000, root.duration_ms),
        depth: maxDepth,
        hasError: spans.some((s) => s.status_code === 2),
        spans,
      })
    }
    return groups.reverse()
  })

  let activeTrace = $derived(
    traceGroups.find((g) => g.traceId === selectedTraceId) ?? traceGroups[0] ?? null,
  )

  let spanDurations = $derived(filteredSpans.map((s) => s.duration_ms))
  let p50 = $derived(formatMs(spanPercentileMs(spanDurations, 0.5)))
  let p95 = $derived(formatMs(spanPercentileMs(spanDurations, 0.95)))
  let p99 = $derived(formatMs(spanPercentileMs(spanDurations, 0.99)))

  let waterfall = $derived.by((): WaterfallRow[] => {
    const g = activeTrace
    if (!g) return []

    const spanIds = new Set(g.spans.map((s) => s.span_id))
    const children = new Map<string, SpanRecord[]>()
    const roots: SpanRecord[] = []

    for (const sp of g.spans) {
      if (!sp.parent_span_id || !spanIds.has(sp.parent_span_id)) {
        roots.push(sp)
      } else {
        const list = children.get(sp.parent_span_id) ?? []
        list.push(sp)
        children.set(sp.parent_span_id, list)
      }
    }

    const totalNs = Math.max(g.endNs - g.startNs, 1)
    const rows: WaterfallRow[] = []
    const q = spanFilter.trim().toLowerCase()

    function walk(sp: SpanRecord, depth: number) {
      const kids = children.get(sp.span_id) ?? []
      const matches = !q || sp.name.toLowerCase().includes(q) || sp.service.toLowerCase().includes(q)
      if (matches) {
        const offsetNs = Math.max(0, sp.start_time_unix_nano - g!.startNs)
        const spanNs = Math.max(sp.end_time_unix_nano - sp.start_time_unix_nano, sp.duration_ms * 1_000_000)
        const leftPct = Math.min(98.5, (offsetNs / totalNs) * 100)
        const widthPct = Math.max(1.5, Math.min(100 - leftPct, (spanNs / totalNs) * 100))
        rows.push({ span: sp, depth, hasChildren: kids.length > 0, leftPct, widthPct })
      }
      if (!collapsed.has(sp.span_id)) {
        for (const ch of kids) walk(ch, depth + 1)
      }
    }

    for (const r of roots) walk(r, 0)
    return rows
  })

  function toggleCollapse(spanId: string) {
    const next = new Set(collapsed)
    if (next.has(spanId)) next.delete(spanId)
    else next.add(spanId)
    collapsed = next
  }
</script>

<div class="flex items-center justify-between gap-2 border-b border-(--border) px-3.5 py-2 text-(--text-dim)">
  <span class="text-[12px] font-medium">
    {studio.selected ?? 'All services'} ({traceGroups.length} traces, {filteredSpans.length} spans)
    {#if filteredSpans.length > 0}
      · <span class="mono tabular">P50 {p50} · P95 {p95} · P99 {p99}</span>
    {/if}
  </span>
  <button class="apple-btn" onclick={() => { selectedTraceId = null; selectedSpan = null; studio.clearOtel() }}>
    <Trash2 size={12} /> Clear
  </button>
</div>

<div class="grid min-h-0 flex-1 grid-cols-[minmax(270px,1fr)_1.75fr]">
  <div class="overflow-auto border-r border-(--border)">
    <table class="w-full border-collapse">
      <thead>
        <tr class="border-b border-(--border) text-left text-[11.5px] font-medium text-(--text-dim)">
          <th class="px-3 py-2">Name</th>
          <th class="px-3 py-2">Services</th>
          <th class="px-3 py-2">Spans</th>
          <th class="px-3 py-2">Duration</th>
        </tr>
      </thead>
      <tbody>
        {#each traceGroups as g (g.traceId)}
          <tr
            class="cursor-pointer border-b border-(--border) hover:bg-(--surface-muted)/60"
            style={activeTrace?.traceId === g.traceId ? 'background: var(--surface-muted);' : ''}
            onclick={() => { selectedTraceId = g.traceId; selectedSpan = g.spans[0] ?? null }}
          >
            <td class="mono px-3 py-1.5">
              <span
                class="mr-1.5 inline-block h-2 w-2 rounded-full"
                style="background: {g.hasError ? '#ff3b30' : '#34c759'};"
              ></span>{g.name}
            </td>
            <td class="px-3 py-1.5">{g.services.join(', ')}</td>
            <td class="tabular px-3 py-1.5 text-(--text-dim)">{g.spans.length}</td>
            <td class="mono tabular px-3 py-1.5">{g.durationMs.toFixed(2)} ms</td>
          </tr>
        {:else}
          <tr><td colspan="4" class="px-3 py-8 text-center text-(--text-dim)">No traces yet. Trigger requests or send OTLP to POST /v1/traces.</td></tr>
        {/each}
      </tbody>
    </table>
  </div>

  {#if activeTrace}
    <section class="flex min-h-0 flex-col">
      <!-- Aspire-style Trace detail summary bar -->
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-(--border) px-4 py-2.5">
        <div class="flex flex-col gap-0.5">
          <div class="flex items-center gap-2">
            <strong class="text-[14px] font-semibold">{activeTrace.services[0]}: {activeTrace.name}</strong>
            <span class="mono text-(--text-dim)">{activeTrace.traceId.slice(0, 8)}</span>
          </div>
          <div class="tabular flex flex-wrap gap-3 text-[11.5px] text-(--text-dim)">
            <span>Duration <strong class="text-(--text)">{activeTrace.durationMs.toFixed(2)}ms</strong></span>
            <span>Resources <strong class="text-(--text)">{activeTrace.services.length}</strong></span>
            <span>Depth <strong class="text-(--text)">{activeTrace.depth}</strong></span>
            <span>Total spans <strong class="text-(--text)">{activeTrace.spans.length}</strong></span>
          </div>
        </div>
        <div class="flex items-center gap-1.5">
          <input class="apple-input w-36" type="search" placeholder="Filter spans…" bind:value={spanFilter} />
          <button
            class="apple-btn"
            onclick={() => studio.openLogsFor(activeTrace!.services[0], 'structured')}
          >
            <Terminal size={12} /> View logs
          </button>
        </div>
      </div>

      <!-- Ruler header -->
      <div class="grid grid-cols-[minmax(190px,1.25fr)_1.6fr_72px] border-b border-(--border) bg-(--surface) px-3 py-1 text-[11px] text-(--text-dim)">
        <span>Name</span>
        <div class="mono tabular grid grid-cols-4 border-l border-(--border) pl-1">
          <span>0ms</span>
          <span>{(activeTrace.durationMs * 0.25).toFixed(2)}ms</span>
          <span>{(activeTrace.durationMs * 0.5).toFixed(2)}ms</span>
          <span class="flex justify-between">
            <span>{(activeTrace.durationMs * 0.75).toFixed(2)}ms</span>
            <span>{activeTrace.durationMs.toFixed(2)}ms</span>
          </span>
        </div>
        <span class="text-right">Duration</span>
      </div>

      <div class="flex-1 overflow-auto">
        {#each waterfall as row (row.span.span_id)}
          <div
            class="grid w-full cursor-pointer grid-cols-[minmax(190px,1.25fr)_1.6fr_72px] items-center border-b border-(--border) px-3 py-1.5 transition-colors hover:bg-(--surface-muted)/60"
            style={selectedSpan === row.span ? 'background: var(--surface-muted);' : ''}
            role="button"
            tabindex="0"
            onclick={() => (selectedSpan = row.span)}
            onkeydown={(e) => e.key === 'Enter' && (selectedSpan = row.span)}
          >
            <span class="flex items-center gap-1.5 overflow-hidden whitespace-nowrap" style="padding-left: {row.depth * 14}px">
              {#if row.hasChildren}
                <button
                  class="inline-flex h-4 w-4 shrink-0 cursor-pointer items-center justify-center rounded border-none bg-transparent text-(--text-dim) hover:text-(--text)"
                  onclick={(e) => { e.stopPropagation(); toggleCollapse(row.span.span_id) }}
                >
                  {#if collapsed.has(row.span.span_id)}<ChevronRight size={12} />{:else}<ChevronDown size={12} />{/if}
                </button>
              {:else}
                <span class="inline-block w-4 shrink-0"></span>
              {/if}
              <span
                class="inline-block h-3.5 w-1 shrink-0 rounded-full"
                style="background: {serviceColor(row.span.service)};"
              ></span>
              <span class="text-[11.5px] font-medium text-(--text-dim)">{row.span.service}</span>
              <span class="mono truncate">{row.span.name}</span>
            </span>

            <!-- Ruler lines + bar -->
            <div class="relative h-5 border-l border-(--border)">
              <div class="pointer-events-none absolute inset-0 grid grid-cols-4">
                <div class="border-r border-(--border)/40"></div>
                <div class="border-r border-(--border)/40"></div>
                <div class="border-r border-(--border)/40"></div>
                <div></div>
              </div>
              <span
                class="absolute top-1 bottom-1 rounded-full"
                style="left: {row.leftPct}%; width: {row.widthPct}%; min-width: 5px; background: {row.span.status_code === 2 ? '#ff3b30' : serviceColor(row.span.service)};"
              ></span>
            </div>

            <span class="mono tabular text-right text-(--text-dim)">{row.span.duration_ms.toFixed(2)}ms</span>
          </div>
        {/each}
      </div>

      {#if selectedSpan}
        <aside class="max-h-36 overflow-auto border-t border-(--border) bg-(--surface) px-3.5 py-2 backdrop-blur-md">
          <div class="mb-1.5 flex items-center justify-between text-[12px]">
            <span class="mono"><strong>{selectedSpan.name}</strong> · span {selectedSpan.span_id}</span>
            {#if selectedSpan.status_message}<span style="color: var(--err-fg);">{selectedSpan.status_message}</span>{/if}
          </div>
          <div class="flex flex-wrap gap-x-3.5 gap-y-1 text-[12px]">
            {#each selectedSpan.attributes as [k, v]}
              <div class="mono"><span class="text-(--text-dim)">{k}:</span> {v}</div>
            {:else}
              <div class="text-(--text-dim)">No attributes</div>
            {/each}
          </div>
        </aside>
      {/if}
    </section>
  {/if}
</div>
