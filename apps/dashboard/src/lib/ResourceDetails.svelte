<script lang="ts">
  import { Eye, EyeOff, Terminal, X } from '@lucide/svelte'
  import { runCommand } from './api'
  import { studio } from './studio.svelte'

  let filter = $state('')
  let revealAll = $state(false)
  let revealed = $state<Set<string>>(new Set())

  let resource = $derived(studio.resources.find((r) => r.name === studio.inspected) ?? null)

  let depNames = $derived(
    resource
      ? resource.references
          .map((id) => studio.resources.find((r) => r.id === id)?.name)
          .filter((n): n is string => Boolean(n))
      : [],
  )

  let envRows = $derived.by(() => {
    if (!resource) return []
    const q = filter.trim().toLowerCase()
    if (!q) return resource.resolved_env
    return resource.resolved_env.filter(
      ([k, v]) => k.toLowerCase().includes(q) || v.toLowerCase().includes(q),
    )
  })

  function isRevealed(key: string): boolean {
    return revealAll || revealed.has(key)
  }

  function toggleRow(key: string) {
    const next = new Set(revealed)
    if (next.has(key)) next.delete(key)
    else next.add(key)
    revealed = next
  }
</script>

{#if resource}
  <aside class="flex w-[420px] shrink-0 flex-col border-l border-(--border) bg-(--surface) backdrop-blur-md">
    <div class="flex items-center gap-2 border-b border-(--border) px-3.5 py-2.5">
      <div class="flex-1">
        <div class="text-[13.5px] font-semibold">{resource.kind}: {resource.name}</div>
      </div>
      <button class="apple-btn text-[11.5px]" onclick={() => studio.openLogsFor(resource!.name, 'console')}>
        <Terminal size={12} /> View console logs
      </button>
      <button class="apple-btn px-1.5 py-1" onclick={() => studio.inspect(null)} title="Close">
        <X size={13} />
      </button>
    </div>

    <div class="grid gap-1.5 border-b border-(--border) px-3.5 py-2.5 text-[12px]">
      <div class="flex items-baseline gap-2">
        <span class="w-20 shrink-0 text-(--text-dim)">Command</span>
        <code class="mono break-all">{resource.command_line}</code>
      </div>
      {#if resource.url}
        <div class="flex items-baseline gap-2">
          <span class="w-20 shrink-0 text-(--text-dim)">Endpoint</span>
          <a class="mono text-(--accent) hover:underline" href={resource.url} target="_blank" rel="noreferrer">{resource.url}</a>
        </div>
      {/if}
      {#if resource.ready}
        <div class="flex items-baseline gap-2">
          <span class="w-20 shrink-0 text-(--text-dim)">Readiness</span>
          <code class="mono">{resource.ready.type === 'http' ? `HTTP GET ${resource.ready.path}` : 'TCP connect'}</code>
        </div>
      {/if}
      {#if resource.args.length > 0}
        <div class="flex items-baseline gap-2">
          <span class="w-20 shrink-0 text-(--text-dim)">Args</span>
          <code class="mono">{resource.args.join(' ')}</code>
        </div>
      {/if}
      {#if resource.volumes.length > 0}
        <div class="flex items-baseline gap-2">
          <span class="w-20 shrink-0 text-(--text-dim)">Volumes</span>
          <span class="mono">{resource.volumes.map(([h, c]) => `${h}:${c}`).join(', ')}</span>
        </div>
      {/if}
      {#if depNames.length > 0}
        <div class="flex items-baseline gap-2">
          <span class="w-20 shrink-0 text-(--text-dim)">References</span>
          <span class="mono">{depNames.join(', ')}</span>
        </div>
      {/if}
      {#if resource.commands.length > 0}
        <div class="flex items-center gap-2 pt-0.5">
          <span class="w-20 shrink-0 text-(--text-dim)">Commands</span>
          <div class="flex flex-wrap gap-1.5">
            {#each resource.commands as c}
              <button class="apple-btn py-0.5 text-[11.5px]" onclick={() => runCommand(resource!.name, c.name)}>
                <Terminal size={12} /> {c.name}
              </button>
            {/each}
          </div>
        </div>
      {/if}
    </div>

    <div class="flex items-center justify-between gap-2 border-b border-(--border) px-3.5 py-2 text-[12px] text-(--text-dim)">
      <span class="font-medium">Environment variables ({envRows.length})</span>
      <div class="flex items-center gap-1.5">
        <button
          class="apple-btn py-0.5 text-[11.5px]"
          title={revealAll ? 'Mask all values' : 'Reveal all values'}
          onclick={() => (revealAll = !revealAll)}
        >
          {#if revealAll}<EyeOff size={12} /> Mask{:else}<Eye size={12} /> Reveal{/if}
        </button>
        <input class="apple-input w-32 py-0.5" type="search" placeholder="Filter…" bind:value={filter} />
      </div>
    </div>

    <div class="flex-1 overflow-auto">
      <table class="w-full border-collapse">
        <tbody>
          {#each envRows as [k, v]}
            <tr class="border-b border-(--border)">
              <td class="mono w-[46%] px-3 py-1.5 align-top break-all text-(--accent)">{k}</td>
              <td class="mono px-2 py-1.5 align-top break-all">
                {#if isRevealed(k)}
                  {v}
                {:else}
                  <span class="tracking-widest text-(--text-dim)">••••••••</span>
                {/if}
              </td>
              <td class="w-8 px-2 py-1 text-right align-top">
                <button
                  class="inline-flex h-6 w-6 cursor-pointer items-center justify-center rounded border-none bg-transparent text-(--text-dim) hover:bg-(--surface-muted) hover:text-(--text)"
                  title={isRevealed(k) ? 'Mask' : 'Reveal'}
                  onclick={() => toggleRow(k)}
                >
                  {#if isRevealed(k)}<EyeOff size={12} />{:else}<Eye size={12} />{/if}
                </button>
              </td>
            </tr>
          {:else}
            <tr><td colspan="3" class="px-3 py-6 text-center text-(--text-dim)">No matching variables</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </aside>
{/if}
