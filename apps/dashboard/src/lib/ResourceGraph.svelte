<script lang="ts">
  import { Info, Play, RotateCw, Square } from '@lucide/svelte'
  import { restartResource, startResource, stopResource } from './api'
  import { studio } from './studio.svelte'
  import type { ResourceInfo } from './types'

  const NODE_W = 224
  const NODE_H = 84
  const COL_GAP = 72
  const ROW_GAP = 24
  const PAD = 24

  interface Positioned {
    r: ResourceInfo
    x: number
    y: number
  }

  let layout = $derived.by(() => {
    const byId = new Map(studio.resources.map((r) => [r.id, r]))
    const depth = new Map<number, number>()

    function calcDepth(id: number, visiting = new Set<number>()): number {
      if (depth.has(id)) return depth.get(id)!
      if (visiting.has(id)) return 0
      visiting.add(id)
      const r = byId.get(id)
      const d = r && r.references.length > 0
        ? Math.max(...r.references.map((dep) => calcDepth(dep, visiting) + 1))
        : 0
      depth.set(id, d)
      return d
    }

    for (const r of studio.resources) calcDepth(r.id)

    const cols = new Map<number, ResourceInfo[]>()
    for (const r of studio.resources) {
      const c = depth.get(r.id) ?? 0
      const list = cols.get(c) ?? []
      list.push(r)
      cols.set(c, list)
    }

    const nodes: Positioned[] = []
    const posById = new Map<number, Positioned>()
    let maxCol = 0
    let maxRows = 1

    for (const [c, list] of cols) {
      maxCol = Math.max(maxCol, c)
      maxRows = Math.max(maxRows, list.length)
      list.forEach((r, row) => {
        const p = { r, x: PAD + c * (NODE_W + COL_GAP), y: PAD + row * (NODE_H + ROW_GAP) }
        nodes.push(p)
        posById.set(r.id, p)
      })
    }

    const edges = studio.resources.flatMap((r) =>
      r.references
        .map((depId) => {
          const from = posById.get(depId)
          const to = posById.get(r.id)
          if (!from || !to) return null
          const x1 = from.x + NODE_W
          const y1 = from.y + NODE_H / 2
          const x2 = to.x
          const y2 = to.y + NODE_H / 2
          const mx = (x1 + x2) / 2
          return {
            key: `${depId}-${r.id}`,
            d: `M ${x1} ${y1} C ${mx} ${y1}, ${mx} ${y2}, ${x2} ${y2}`,
          }
        })
        .filter((e): e is { key: string; d: string } => e !== null),
    )

    const width = PAD * 2 + (maxCol + 1) * NODE_W + maxCol * COL_GAP
    const height = PAD * 2 + maxRows * NODE_H + (maxRows - 1) * ROW_GAP
    return { nodes, edges, width: Math.max(width, 320), height: Math.max(height, 200) }
  })

  function dotColor(state: string): string {
    if (state === 'running') return '#34c759'
    if (state === 'waiting' || state === 'starting') return '#ff9f0a'
    if (state === 'failed') return '#ff3b30'
    return '#8e8e93'
  }
</script>

<div class="flex-1 overflow-auto" style="background: radial-gradient(var(--grid-dot) 1px, transparent 1px) 0 0 / 16px 16px;">
  <svg width={layout.width} height={layout.height}>
    <defs>
      <marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto">
        <path d="M 0 1 L 10 5 L 0 9 z" fill="var(--text-dim)" />
      </marker>
    </defs>

    {#each layout.edges as e (e.key)}
      <path d={e.d} fill="none" stroke="var(--text-dim)" stroke-opacity="0.5" stroke-width="1.5" marker-end="url(#arrow)" />
    {/each}

    {#each layout.nodes as n (n.r.id)}
      <g
        transform="translate({n.x}, {n.y})"
        class="cursor-pointer"
        role="button"
        tabindex="0"
        onclick={() => studio.select(studio.selected === n.r.name ? null : n.r.name)}
        onkeydown={(e) => e.key === 'Enter' && studio.select(studio.selected === n.r.name ? null : n.r.name)}
      >
        <rect
          width={NODE_W}
          height={NODE_H}
          rx="12"
          fill="var(--surface-solid)"
          stroke={studio.selected === n.r.name ? 'var(--accent)' : 'var(--border)'}
          stroke-width={studio.selected === n.r.name ? '2' : '1.25'}
        />
        <circle cx="16" cy="22" r="4.5" fill={dotColor(n.r.status.state)} />
        <text x="27" y="26" fill="var(--text)" font-size="13" font-weight="600">{n.r.name}</text>
        <text x="16" y="46" fill="var(--text-dim)" font-size="11.5">{n.r.kind} · {n.r.status.state}</text>
        <text x="16" y="65" fill="var(--accent)" font-size="11.5" class="mono">{n.r.url ?? 'no endpoint'}</text>

        <foreignObject x={NODE_W - 104} y="9" width="96" height="24">
          <div class="flex justify-end gap-0.5">
            <button class="g-btn" title="Details & Env" onclick={(e) => { e.stopPropagation(); studio.inspect(n.r.name) }}>
              <Info size={11} />
            </button>
            <button class="g-btn" title="Start" onclick={(e) => { e.stopPropagation(); startResource(n.r.name) }}>
              <Play size={11} />
            </button>
            <button class="g-btn" title="Restart" onclick={(e) => { e.stopPropagation(); restartResource(n.r.name) }}>
              <RotateCw size={11} />
            </button>
            <button class="g-btn" title="Stop" onclick={(e) => { e.stopPropagation(); stopResource(n.r.name) }}>
              <Square size={10} />
            </button>
          </div>
        </foreignObject>
      </g>
    {/each}
  </svg>
</div>

<style>
  .g-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 21px;
    height: 21px;
    border-radius: 5px;
    border: 1px solid var(--border);
    background: var(--surface-muted);
    color: var(--text-dim);
    cursor: pointer;
  }
  .g-btn:hover {
    color: var(--text);
  }
</style>
