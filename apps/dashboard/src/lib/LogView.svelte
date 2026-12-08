<script lang="ts">
  import { Download, Pause, Play, Terminal, Trash2 } from '@lucide/svelte'
  import { tick } from 'svelte'
  import { studio } from './studio.svelte'

  const TAG_COLORS = ['#0891b2', '#8b5cf6', '#d97706', '#059669', '#2563eb', '#e11d48']

  function resourceColor(name: string): string {
    let h = 0
    for (let i = 0; i < name.length; i++) h = (h * 31 + name.charCodeAt(i)) | 0
    return TAG_COLORS[Math.abs(h) % TAG_COLORS.length]
  }

  let box: HTMLDivElement
  let stick = true
  let paused = $state(false)
  let query = $state('')
  let streamFilter = $state<'all' | 'stdout' | 'stderr'>('all')

  let filtered = $derived.by(() => {
    const q = query.trim().toLowerCase()
    return studio.logs.filter((l) => {
      if (streamFilter !== 'all' && l.stream !== streamFilter) return false
      if (q && !l.line.toLowerCase().includes(q) && !l.resource.toLowerCase().includes(q)) return false
      return true
    })
  })

  const onScroll = () => {
    stick = box.scrollTop + box.clientHeight >= box.scrollHeight - 20
  }

  $effect(() => {
    filtered.length
    if (stick && !paused) tick().then(() => (box.scrollTop = box.scrollHeight))
  })

  function downloadLogs() {
    const text = filtered.map((l) => `[${l.resource}] [${l.stream}] ${l.line}`).join('\n')
    const blob = new Blob([text], { type: 'text/plain' })
    const a = document.createElement('a')
    a.href = URL.createObjectURL(blob)
    a.download = `${studio.selected ?? 'studio'}.log`
    a.click()
    URL.revokeObjectURL(a.href)
  }
</script>

<div class="flex flex-wrap items-center justify-between gap-2 border-b border-(--border) px-3.5 py-2 text-(--text-dim)">
  <span class="text-[12px] font-medium">{studio.selected ?? 'All resources'} ({filtered.length})</span>
  <div class="flex items-center gap-1.5">
    <input class="apple-input w-40" type="search" placeholder="Search logs…" bind:value={query} />
    <select class="apple-input" bind:value={streamFilter}>
      <option value="all">All</option>
      <option value="stdout">stdout</option>
      <option value="stderr">stderr</option>
    </select>
    <button class="apple-btn" onclick={() => (paused = !paused)}>
      {#if paused}<Play size={12} /> Resume{:else}<Pause size={12} /> Pause{/if}
    </button>
    <button class="apple-btn" onclick={downloadLogs}><Download size={12} /> Download</button>
    <button class="apple-btn" onclick={() => studio.clearLogs()}><Trash2 size={12} /> Clear</button>
  </div>
</div>

<div class="mono flex-1 overflow-auto px-3.5 py-2 leading-relaxed whitespace-pre-wrap" bind:this={box} onscroll={onScroll}>
  {#each filtered as l}
    <div style={l.stream === 'stderr' ? 'color: var(--err-fg);' : ''}>
      {#if !studio.selected}<span class="font-semibold" style="color: {resourceColor(l.resource)};">[{l.resource}]</span>{' '}{/if}{l.line}
    </div>
  {:else}
    <div class="flex h-full flex-col items-center justify-center gap-2 py-12 font-sans text-(--text-dim)">
      <Terminal size={24} class="opacity-40" />
      <span class="text-[13px] font-medium">No console logs matching filter</span>
      <span class="text-[12px]">Start a resource or adjust your search query.</span>
    </div>
  {/each}
</div>
