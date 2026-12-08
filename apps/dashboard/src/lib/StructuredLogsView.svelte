<script lang="ts">
  import { Download, Trash2 } from '@lucide/svelte'
  import { studio } from './studio.svelte'

  let query = $state('')
  let level = $state<'ALL' | 'INFO' | 'WARN' | 'ERROR'>('ALL')

  let filtered = $derived.by(() => {
    const q = query.trim().toLowerCase()
    return studio.otelLogs.filter((l) => {
      if (studio.selected && l.service !== studio.selected) return false
      if (level !== 'ALL' && l.severity.toUpperCase() !== level) return false
      if (q && !l.body.toLowerCase().includes(q) && !l.service.toLowerCase().includes(q)) return false
      return true
    })
  })

  function sevStyle(sev: string): string {
    const s = sev.toLowerCase()
    if (s === 'error' || s === 'fatal') return 'background: var(--err-bg); color: var(--err-fg);'
    if (s === 'warn') return 'background: var(--warn-bg); color: var(--warn-fg);'
    if (s === 'info') return 'background: var(--info-bg); color: var(--info-fg);'
    return 'background: var(--idle-bg); color: var(--idle-fg);'
  }

  function downloadJson() {
    const blob = new Blob([JSON.stringify(filtered, null, 2)], { type: 'application/json' })
    const a = document.createElement('a')
    a.href = URL.createObjectURL(blob)
    a.download = `${studio.selected ?? 'studio'}-structured.json`
    a.click()
    URL.revokeObjectURL(a.href)
  }
</script>

<div class="flex flex-wrap items-center justify-between gap-2 border-b border-(--border) px-3 py-2 text-(--text-dim)">
  <span class="text-[12px] font-medium">{studio.selected ?? 'All services'} ({filtered.length} records)</span>
  <div class="flex items-center gap-1.5">
    <input class="apple-input w-40" type="search" placeholder="Search structured…" bind:value={query} />
    <select class="apple-input" bind:value={level}>
      <option value="ALL">All levels</option>
      <option value="INFO">INFO</option>
      <option value="WARN">WARN</option>
      <option value="ERROR">ERROR</option>
    </select>
    <button class="apple-btn" onclick={downloadJson}><Download size={12} /> Download</button>
    <button class="apple-btn" onclick={() => studio.clearOtel()}><Trash2 size={12} /> Clear</button>
  </div>
</div>

<div class="flex-1 overflow-auto">
  <table class="w-full border-collapse">
    <thead>
      <tr class="border-b border-(--border) text-left text-[11.5px] font-medium text-(--text-dim)">
        <th class="px-3 py-2">Severity</th>
        <th class="px-3 py-2">Service</th>
        <th class="px-3 py-2">Body</th>
        <th class="px-3 py-2">Trace</th>
      </tr>
    </thead>
    <tbody>
      {#each [...filtered].reverse() as l}
        <tr class="border-b border-(--border)">
          <td class="px-3 py-1.5">
            <span class="rounded-md px-1.5 py-0.5 text-[11px] font-medium" style={sevStyle(l.severity)}>{l.severity}</span>
          </td>
          <td class="px-3 py-1.5">{l.service}</td>
          <td class="mono px-3 py-1.5">{l.body}</td>
          <td class="mono px-3 py-1.5 text-(--text-dim)">{l.trace_id ? l.trace_id.slice(0, 8) : '-'}</td>
        </tr>
      {:else}
        <tr><td colspan="4" class="px-3 py-8 text-center text-(--text-dim)">No OTLP logs yet. Send JSON to POST /v1/logs.</td></tr>
      {/each}
    </tbody>
  </table>
</div>
