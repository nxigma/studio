<script lang="ts">
  import { AlertCircle, CheckCircle2, Info, X } from '@lucide/svelte'
  import { toast } from './toast.svelte'
</script>

<div class="pointer-events-none fixed right-4 bottom-4 z-50 flex flex-col gap-2">
  {#each toast.items as item (item.id)}
    <div
      class="pointer-events-auto flex items-center gap-2.5 rounded-xl border border-(--border) bg-(--surface) px-3.5 py-2.5 text-[12.5px] font-medium shadow-lg backdrop-blur-md"
    >
      {#if item.kind === 'success'}
        <CheckCircle2 size={15} style="color: var(--ok-fg);" />
      {:else if item.kind === 'error'}
        <AlertCircle size={15} style="color: var(--err-fg);" />
      {:else}
        <Info size={15} style="color: var(--accent);" />
      {/if}
      <span>{item.message}</span>
      <button
        class="ml-1 inline-flex h-5 w-5 cursor-pointer items-center justify-center rounded border-none bg-transparent text-(--text-dim) hover:text-(--text)"
        onclick={() => toast.dismiss(item.id)}
      >
        <X size={12} />
      </button>
    </div>
  {/each}
</div>
