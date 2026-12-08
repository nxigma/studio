<script lang="ts">
  import { Info, Play, RotateCw, Square } from '@lucide/svelte'
  import { onMount } from 'svelte'
  import { restartResource, startResource, stopResource } from './api'
  import { studio } from './studio.svelte'

  let now = $state(Date.now())

  onMount(() => {
    const t = setInterval(() => (now = Date.now()), 1000)
    return () => clearInterval(t)
  })

  function formatStarted(ms: number | null): string {
    if (ms == null) return '-'
    const secs = Math.max(0, Math.floor((now - ms) / 1000))
    const age = secs < 60 ? `${secs}s` : secs < 3600 ? `${Math.floor(secs / 60)}m` : `${Math.floor(secs / 3600)}h`
    return `${new Date(ms).toLocaleTimeString()} · ${age}`
  }

  function badgeStyle(state: string): string {
    if (state === 'running') return 'background: var(--ok-bg); color: var(--ok-fg);'
    if (state === 'waiting' || state === 'starting') return 'background: var(--warn-bg); color: var(--warn-fg);'
    if (state === 'failed') return 'background: var(--err-bg); color: var(--err-fg);'
    return 'background: var(--idle-bg); color: var(--idle-fg);'
  }
</script>

<table class="w-full border-collapse">
  <thead>
    <tr class="border-b border-(--border) text-left text-[11.5px] font-medium text-(--text-dim)">
      <th class="px-3 py-2">Name</th>
      <th class="px-3 py-2">Kind</th>
      <th class="px-3 py-2">Endpoint</th>
      <th class="px-3 py-2">Started</th>
      <th class="px-3 py-2">Status</th>
      <th class="px-3 py-2 text-right">Actions</th>
    </tr>
  </thead>
  <tbody>
    {#each studio.resources as r (r.name)}
      <tr
        class="cursor-pointer border-b border-(--border) transition-colors hover:bg-(--surface-muted)/60"
        style={studio.selected === r.name ? 'background: var(--surface-muted);' : ''}
        onclick={() => studio.select(studio.selected === r.name ? null : r.name)}
      >
        <td class="px-3 py-2 font-medium">
          <span>{r.name}</span>
          {#if r.watch}
            <span
              class="ml-1.5 rounded-md border border-(--border) px-1.5 py-0.5 text-[10.5px] font-normal text-(--text-dim)"
              title="Auto-restart on file change"
            >
              watch
            </span>
          {/if}
        </td>
        <td class="px-3 py-2 text-(--text-dim)">{r.kind}</td>
        <td class="px-3 py-2">
          {#if r.url}
            <a
              class="mono text-(--accent) hover:underline"
              href={r.url}
              target="_blank"
              rel="noreferrer"
              onclick={(e) => e.stopPropagation()}
            >
              {r.url}
            </a>
          {:else}
            <span class="text-(--text-dim)">-</span>
          {/if}
        </td>
        <td class="mono tabular px-3 py-2 text-(--text-dim)">{formatStarted(r.started_at_unix_ms)}</td>
        <td class="px-3 py-2">
          <span
            class="inline-flex items-center rounded-full px-2 py-0.5 text-[11.5px] font-medium"
            style={badgeStyle(r.status.state)}
            title={r.status.error ?? ''}
          >
            {r.status.state}{r.status.code != null ? ` (${r.status.code})` : ''}
          </span>
        </td>
        <td class="px-3 py-2 text-right whitespace-nowrap">
          <div class="inline-flex items-center gap-1">
            <button
              class="icon-btn"
              class:active={studio.inspected === r.name}
              title="Details & Env"
              onclick={(e) => { e.stopPropagation(); studio.inspect(r.name) }}
            >
              <Info size={13} />
            </button>
            <button
              class="icon-btn"
              title="Start"
              onclick={(e) => { e.stopPropagation(); startResource(r.name) }}
            >
              <Play size={13} />
            </button>
            <button
              class="icon-btn"
              title="Restart"
              onclick={(e) => { e.stopPropagation(); restartResource(r.name) }}
            >
              <RotateCw size={13} />
            </button>
            <button
              class="icon-btn"
              title="Stop"
              onclick={(e) => { e.stopPropagation(); stopResource(r.name) }}
            >
              <Square size={12} />
            </button>
          </div>
        </td>
      </tr>
    {/each}
  </tbody>
</table>

<style>
  .icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    border: 1px solid transparent;
    background: transparent;
    color: var(--text-dim);
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease, border-color 120ms ease;
  }
  .icon-btn:hover {
    background: var(--surface-solid);
    border-color: var(--border);
    color: var(--text);
  }
  .icon-btn.active {
    background: var(--info-bg);
    color: var(--info-fg);
    border-color: transparent;
  }
</style>
