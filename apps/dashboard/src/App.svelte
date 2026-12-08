<script lang="ts">
  import {
    Activity,
    BarChart3,
    Boxes,
    FileJson,
    GitFork,
    ListFilter,
    Monitor,
    Moon,
    PanelLeftClose,
    PanelLeftOpen,
    Play,
    Square,
    Sun,
    Table2,
    Terminal,
  } from '@lucide/svelte'
  import { onMount } from 'svelte'
  import { startAll, stopAll } from './lib/api'
  import ConfirmDialog from './lib/ConfirmDialog.svelte'
  import LogView from './lib/LogView.svelte'
  import MetricsView from './lib/MetricsView.svelte'
  import OpenApiView from './lib/OpenApiView.svelte'
  import ResourceDetails from './lib/ResourceDetails.svelte'
  import ResourceGraph from './lib/ResourceGraph.svelte'
  import ResourceTable from './lib/ResourceTable.svelte'
  import StructuredLogsView from './lib/StructuredLogsView.svelte'
  import ToastHost from './lib/ToastHost.svelte'
  import TracesView from './lib/TracesView.svelte'
  import { studio } from './lib/studio.svelte'
  import { theme } from './lib/theme.svelte'

  let resourceView = $state<'table' | 'graph'>('table')
  let sidebarCollapsed = $state(false)

  let structuredCount = $derived(
    (studio.selected
      ? studio.otelLogs.filter((l) => l.service === studio.selected)
      : studio.otelLogs
    ).length,
  )
  let traceCount = $derived(
    (studio.selected
      ? studio.traces.filter((s) => s.service === studio.selected)
      : studio.traces
    ).length,
  )
  let metricCount = $derived(
    (studio.selected
      ? studio.metrics.filter((m) => m.service === studio.selected)
      : studio.metrics
    ).reduce((n, m) => n + m.points.length, 0),
  )

  onMount(() => {
    const stopTheme = theme.init()
    studio.init()
    return () => {
      stopTheme()
      studio.close()
    }
  })
</script>

<header class="flex items-center gap-3 border-b border-(--border) bg-(--surface) px-4 py-2.5 backdrop-blur-md">
  <div class="flex flex-1 items-center gap-2.5">
    <img src="/nxigma-appicon-light.svg" alt="Nxigma" class="h-6 w-6 rounded-lg dark:hidden" />
    <img src="/nxigma-appicon-dark.svg" alt="Nxigma" class="hidden h-6 w-6 rounded-lg dark:block" />
    <h1 class="m-0 text-[14.5px] font-semibold tracking-tight">Nxigma Studio</h1>
    <span class="rounded-md border border-(--border) bg-(--surface-muted) px-1.5 py-0.5 text-[10.5px] font-medium text-(--text-dim)">
      RustNX
    </span>
    <span class="inline-flex items-center gap-1.5 rounded-full border border-(--border) bg-(--surface-solid) px-2 py-0.5 text-[11px] text-(--text-dim)">
      <span
        class="h-1.5 w-1.5 rounded-full"
        style="background: {studio.connection === 'live' ? '#34c759' : '#ff9f0a'};"
      ></span>
      {studio.connection}
    </span>
  </div>

  <!-- Resource scope selector -->
  <select
    class="apple-input"
    value={studio.selected ?? ''}
    onchange={(e) => studio.select((e.target as HTMLSelectElement).value || null)}
  >
    <option value="">All resources</option>
    {#each studio.resources as r}
      <option value={r.name}>{r.name}</option>
    {/each}
  </select>

  <!-- Apple-style segmented theme switcher -->
  <div class="inline-flex rounded-lg border border-(--border) bg-(--surface-muted) p-0.5" role="group" aria-label="Theme">
    <button class="seg-btn" class:active={theme.mode === 'light'} title="Light theme" onclick={() => theme.set('light')}>
      <Sun size={13} />
    </button>
    <button class="seg-btn" class:active={theme.mode === 'dark'} title="Dark theme" onclick={() => theme.set('dark')}>
      <Moon size={13} />
    </button>
    <button class="seg-btn" class:active={theme.mode === 'system'} title="System theme" onclick={() => theme.set('system')}>
      <Monitor size={13} />
    </button>
  </div>

  <div class="flex items-center gap-1.5">
    <button class="apple-btn primary" onclick={startAll}><Play size={12} /> Start all</button>
    <button class="apple-btn" onclick={stopAll}><Square size={11} /> Stop all</button>
  </div>
</header>

<div class="flex min-h-0 flex-1">
  <!-- Apple-style macOS sidebar -->
  <nav
    class="flex shrink-0 flex-col justify-between border-r border-(--border) bg-(--surface) px-2.5 py-3 backdrop-blur-md transition-[width] duration-150"
    style="width: {sidebarCollapsed ? '56px' : '208px'};"
  >
    <div class="flex flex-col gap-4">
      <div class="flex flex-col gap-0.5">
        {#if !sidebarCollapsed}
          <div class="px-2.5 pb-1 text-[10.5px] font-semibold tracking-wider text-(--text-dim) uppercase">
            Application
          </div>
        {/if}
        <button
          class="nav-row"
          class:collapsed={sidebarCollapsed}
          class:active={studio.page === 'resources'}
          title="Resources"
          onclick={() => (studio.page = 'resources')}
        >
          <span class="flex items-center gap-2.5">
            <Boxes size={15} />
            {#if !sidebarCollapsed}<span>Resources</span>{/if}
          </span>
          {#if !sidebarCollapsed}
            <span class="nav-pill">{studio.resources.length}</span>
          {/if}
        </button>
        <button
          class="nav-row"
          class:collapsed={sidebarCollapsed}
          class:active={studio.page === 'openapi'}
          title="OpenAPI"
          onclick={() => (studio.page = 'openapi')}
        >
          <span class="flex items-center gap-2.5">
            <FileJson size={15} />
            {#if !sidebarCollapsed}<span>OpenAPI</span>{/if}
          </span>
        </button>
      </div>

      <div class="flex flex-col gap-0.5">
        {#if !sidebarCollapsed}
          <div class="px-2.5 pb-1 text-[10.5px] font-semibold tracking-wider text-(--text-dim) uppercase">
            Observability
          </div>
        {/if}
        <button
          class="nav-row"
          class:collapsed={sidebarCollapsed}
          class:active={studio.page === 'console'}
          title="Console"
          onclick={() => (studio.page = 'console')}
        >
          <span class="flex items-center gap-2.5">
            <Terminal size={15} />
            {#if !sidebarCollapsed}<span>Console</span>{/if}
          </span>
          {#if !sidebarCollapsed && studio.logs.length > 0}
            <span class="nav-pill">{studio.logs.length}</span>
          {/if}
        </button>
        <button
          class="nav-row"
          class:collapsed={sidebarCollapsed}
          class:active={studio.page === 'structured'}
          title="Structured"
          onclick={() => (studio.page = 'structured')}
        >
          <span class="flex items-center gap-2.5">
            <ListFilter size={15} />
            {#if !sidebarCollapsed}<span>Structured</span>{/if}
          </span>
          {#if !sidebarCollapsed && structuredCount > 0}
            <span class="nav-pill">{structuredCount}</span>
          {/if}
        </button>
        <button
          class="nav-row"
          class:collapsed={sidebarCollapsed}
          class:active={studio.page === 'traces'}
          title="Traces"
          onclick={() => (studio.page = 'traces')}
        >
          <span class="flex items-center gap-2.5">
            <Activity size={15} />
            {#if !sidebarCollapsed}<span>Traces</span>{/if}
          </span>
          {#if !sidebarCollapsed && traceCount > 0}
            <span class="nav-pill">{traceCount}</span>
          {/if}
        </button>
        <button
          class="nav-row"
          class:collapsed={sidebarCollapsed}
          class:active={studio.page === 'metrics'}
          title="Metrics"
          onclick={() => (studio.page = 'metrics')}
        >
          <span class="flex items-center gap-2.5">
            <BarChart3 size={15} />
            {#if !sidebarCollapsed}<span>Metrics</span>{/if}
          </span>
          {#if !sidebarCollapsed && metricCount > 0}
            <span class="nav-pill">{metricCount}</span>
          {/if}
        </button>
      </div>
    </div>

    <div class="flex flex-col gap-1.5">
      {#if !sidebarCollapsed && studio.version}
        <div class="mono px-2.5 text-[11px] text-(--text-dim)">v{studio.version}</div>
      {/if}
      <button
        class="nav-row text-(--text-dim)"
        class:collapsed={sidebarCollapsed}
        title={sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
        onclick={() => (sidebarCollapsed = !sidebarCollapsed)}
      >
        <span class="flex items-center gap-2.5">
          {#if sidebarCollapsed}
            <PanelLeftOpen size={15} />
          {:else}
            <PanelLeftClose size={15} />
            <span class="text-[12px]">Collapse</span>
          {/if}
        </span>
      </button>
    </div>
  </nav>

  <main class="flex min-w-0 flex-1 flex-col">
    {#if studio.page === 'resources'}
      <div class="flex items-center justify-between border-b border-(--border) bg-(--surface) px-4 py-2 backdrop-blur-md">
        <div class="flex items-center gap-3">
          <h2 class="m-0 text-[15px] font-semibold">Resources</h2>
          <div class="inline-flex rounded-lg border border-(--border) bg-(--surface-muted) p-0.5">
            <button class="seg-btn" class:active={resourceView === 'table'} onclick={() => (resourceView = 'table')}>
              <Table2 size={12} /> Table
            </button>
            <button class="seg-btn" class:active={resourceView === 'graph'} onclick={() => (resourceView = 'graph')}>
              <GitFork size={12} /> Graph
            </button>
          </div>
        </div>
        <span class="text-[12px] text-(--text-dim)">{studio.resources.length} resources</span>
      </div>

      <div class="flex min-h-0 flex-1">
        <div class="flex min-w-0 flex-1 flex-col overflow-auto">
          {#if resourceView === 'table'}
            <ResourceTable />
          {:else}
            <ResourceGraph />
          {/if}
        </div>
        <ResourceDetails />
      </div>
    {:else if studio.page === 'console'}
      <LogView />
    {:else if studio.page === 'structured'}
      <StructuredLogsView />
    {:else if studio.page === 'traces'}
      <TracesView />
    {:else if studio.page === 'metrics'}
      <MetricsView />
    {:else}
      <OpenApiView />
    {/if}
  </main>
</div>

<ConfirmDialog />
<ToastHost />

<style>
  :global(#app) {
    display: flex;
    flex-direction: column;
  }
  .seg-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    border: none;
    background: transparent;
    color: var(--text-dim);
    padding: 3px 8px;
    border-radius: 6px;
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease;
  }
  .seg-btn.active {
    background: var(--surface-solid);
    color: var(--text);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.08);
  }
  .nav-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    border: none;
    background: transparent;
    color: var(--text);
    padding: 6px 10px;
    border-radius: 8px;
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease;
  }
  .nav-row.collapsed {
    justify-content: center;
    padding: 8px 0;
  }
  .nav-row:hover {
    background: var(--surface-muted);
  }
  .nav-row.active {
    background: var(--info-bg);
    color: var(--accent);
    font-weight: 600;
  }
  .nav-pill {
    font-size: 11px;
    font-weight: 500;
    color: var(--text-dim);
    background: var(--surface-muted);
    padding: 1px 6px;
    border-radius: 999px;
    font-variant-numeric: tabular-nums;
  }
  .nav-row.active .nav-pill {
    background: var(--surface-solid);
    color: var(--accent);
  }
</style>
