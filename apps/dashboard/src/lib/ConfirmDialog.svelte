<script lang="ts">
  import { AlertTriangle } from '@lucide/svelte'
  import { confirmDialog } from './confirm.svelte'
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape' && confirmDialog.pending) confirmDialog.answer(false)
  }}
/>

{#if confirmDialog.pending}
  {@const p = confirmDialog.pending}
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/35 p-4 backdrop-blur-xs"
    role="dialog"
    aria-modal="true"
  >
    <div class="w-full max-w-[360px] rounded-2xl border border-(--border) bg-(--surface-solid) p-5 shadow-2xl">
      <div class="mb-2 flex items-center gap-2.5">
        <span
          class="inline-flex h-8 w-8 items-center justify-center rounded-full"
          style={p.danger ? 'background: var(--err-bg); color: var(--err-fg);' : 'background: var(--info-bg); color: var(--info-fg);'}
        >
          <AlertTriangle size={16} />
        </span>
        <h3 class="m-0 text-[15px] font-semibold">{p.title}</h3>
      </div>
      <p class="m-0 mb-4 text-[13px] text-(--text-dim)">{p.detail}</p>
      <div class="flex justify-end gap-2">
        <button class="apple-btn" onclick={() => confirmDialog.answer(false)}>Cancel</button>
        <button
          class="apple-btn font-semibold {p.danger ? 'destructive' : 'primary'}"
          onclick={() => confirmDialog.answer(true)}
        >
          {p.confirmLabel ?? 'Confirm'}
        </button>
      </div>
    </div>
  </div>
{/if}
