<script lang="ts">
  import { X } from '@lucide/svelte';
  import { t } from '../lib/i18n/index.svelte';
  import { dismissToast, toasts } from '../lib/toast.svelte';
</script>

<div
  class="pointer-events-none fixed inset-x-0 bottom-0 z-50 flex flex-col items-center gap-2 p-3 pb-[calc(5.5rem+env(safe-area-inset-bottom))] lg:items-end lg:pb-6"
  aria-live="polite"
  aria-atomic="false"
  data-testid="toasts"
>
  {#each toasts as item (item.id)}
    <div
      class="anim-in pointer-events-auto flex max-w-md items-start gap-3 rounded-xl border px-4 py-3 shadow-lg"
      class:border-line={item.kind !== 'error'}
      class:bg-surface={item.kind !== 'error'}
      class:bg-danger-soft={item.kind === 'error'}
      style={item.kind === 'error' ? 'border-color: var(--danger)' : ''}
      role={item.kind === 'error' ? 'alert' : 'status'}
      data-testid="toast"
    >
      <p class="min-w-0 flex-1 text-sm">{item.text}</p>
      <button type="button" class="btn btn-ghost btn-sm btn-icon -my-1 -mr-2" aria-label={t('common.close')} onclick={() => dismissToast(item.id)}>
        <X size={16} aria-hidden="true" />
      </button>
    </div>
  {/each}
</div>
