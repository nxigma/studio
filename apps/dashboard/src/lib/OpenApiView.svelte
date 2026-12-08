<script lang="ts">
  import { ExternalLink, FileJson, Play, RefreshCw } from '@lucide/svelte'
  import { getOpenApi, startResource } from './api'
  import { studio } from './studio.svelte'

  interface EndpointRow {
    method: string
    path: string
    summary: string
  }

  let loading = $state(false)
  let error = $state<string | null>(null)
  let spec = $state<Record<string, any> | null>(null)
  let activeService = $state<string | null>(null)

  let candidates = $derived(
    studio.resources.filter((r) => r.openapi_path != null || r.url != null),
  )

  let target = $derived(
    (studio.selected ? candidates.find((r) => r.name === studio.selected) : null) ??
      candidates.find((r) => r.name === activeService) ??
      candidates.find((r) => r.openapi_path != null) ??
      candidates[0] ??
      null,
  )

  let endpoints = $derived.by((): EndpointRow[] => {
    const paths = spec?.paths
    if (!paths || typeof paths !== 'object') return []
    const rows: EndpointRow[] = []
    for (const [path, ops] of Object.entries(paths)) {
      if (!ops || typeof ops !== 'object') continue
      for (const [method, op] of Object.entries(ops as Record<string, any>)) {
        if (!['get', 'post', 'put', 'patch', 'delete', 'head', 'options'].includes(method)) continue
        rows.push({
          method: method.toUpperCase(),
          path,
          summary: op?.summary || op?.operationId || '',
        })
      }
    }
    return rows
  })

  function methodStyle(m: string): string {
    if (m === 'POST') return 'background: var(--ok-bg); color: var(--ok-fg);'
    if (m === 'PUT' || m === 'PATCH') return 'background: var(--warn-bg); color: var(--warn-fg);'
    if (m === 'DELETE') return 'background: var(--err-bg); color: var(--err-fg);'
    return 'background: var(--info-bg); color: var(--info-fg);'
  }

  async function load(name: string) {
    loading = true
    error = null
    try {
      spec = await getOpenApi(name)
    } catch (e) {
      spec = null
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  $effect(() => {
    if (target) load(target.name)
    else spec = null
  })
</script>

<div class="flex items-center justify-between gap-2 border-b border-(--border) px-3.5 py-2 text-(--text-dim)">
  <div class="flex items-center gap-2">
    <span class="text-[12px] font-medium">OpenAPI</span>
    {#if candidates.length > 0}
      <select
        class="apple-input"
        value={target?.name ?? ''}
        onchange={(e) => (activeService = (e.target as HTMLSelectElement).value)}
      >
        {#each candidates as c}
          <option value={c.name}>{c.name}</option>
        {/each}
      </select>
    {/if}
    {#if spec?.info}
      <span class="text-[12px]">{spec.info.title} {spec.info.version}</span>
    {/if}
  </div>
  <div class="flex items-center gap-1.5">
    {#if target?.url}
      <a class="apple-btn text-(--accent) no-underline" href="{target.url}/scalar" target="_blank" rel="noreferrer">
        Open Scalar UI <ExternalLink size={12} />
      </a>
    {/if}
    {#if target}
      <button class="apple-btn" onclick={() => load(target.name)} disabled={loading}>
        <RefreshCw size={12} class={loading ? 'animate-spin' : ''} />
        {loading ? 'Loading…' : 'Refresh'}
      </button>
    {/if}
  </div>
</div>

<div class="flex-1 overflow-auto">
  {#if error || !target}
    <div class="flex h-full items-center justify-center p-6">
      <div class="w-full max-w-[420px] rounded-2xl border border-(--border) bg-(--surface-solid) p-6 text-center shadow-xs">
        <div class="mx-auto mb-3 inline-flex h-10 w-10 items-center justify-center rounded-xl bg-(--info-bg) text-(--accent)">
          <FileJson size={20} />
        </div>
        <h3 class="m-0 text-[14.5px] font-semibold">
          {target ? 'OpenAPI spec unavailable' : 'No HTTP resources'}
        </h3>
        <p class="mt-1.5 mb-4 text-[12.5px] text-(--text-dim)">
          {#if error}
            {error}. Make sure the service is running and exposes
            <code class="mono">{target?.openapi_path ?? '/openapi.json'}</code>.
          {:else}
            Add a resource with <code class="mono">.with_port(...)</code> and <code class="mono">.with_openapi(...)</code>.
          {/if}
        </p>
        {#if target}
          <div class="flex justify-center gap-2">
            {#if target.status.state !== 'running'}
              <button
                class="apple-btn primary"
                onclick={async () => {
                  await startResource(target!.name)
                  setTimeout(() => load(target!.name), 1500)
                }}
              >
                <Play size={12} /> Start {target.name}
              </button>
            {/if}
            <button class="apple-btn" onclick={() => load(target.name)}>
              <RefreshCw size={12} /> Retry
            </button>
          </div>
        {/if}
      </div>
    </div>
  {:else}
    <table class="w-full border-collapse">
      <thead>
        <tr class="border-b border-(--border) text-left text-[11.5px] font-medium text-(--text-dim)">
          <th class="px-3 py-2">Method</th>
          <th class="px-3 py-2">Path</th>
          <th class="px-3 py-2">Summary</th>
        </tr>
      </thead>
      <tbody>
        {#each endpoints as ep}
          <tr class="border-b border-(--border)">
            <td class="px-3 py-1.5">
              <span class="rounded-md px-1.5 py-0.5 text-[11px] font-semibold" style={methodStyle(ep.method)}>
                {ep.method}
              </span>
            </td>
            <td class="mono px-3 py-1.5">
              {#if target.url && ep.method === 'GET' && !ep.path.includes(':')}
                <a class="text-(--accent) hover:underline" href="{target.url}{ep.path}" target="_blank" rel="noreferrer">{ep.path}</a>
              {:else}
                {ep.path}
              {/if}
            </td>
            <td class="px-3 py-1.5 text-(--text-dim)">{ep.summary || '-'}</td>
          </tr>
        {:else}
          <tr><td colspan="3" class="px-3 py-8 text-center text-(--text-dim)">No OpenAPI operations found.</td></tr>
        {/each}
      </tbody>
    </table>
  {/if}
</div>
