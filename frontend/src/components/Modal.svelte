<script lang="ts">
  import type { Snippet } from 'svelte';
  import { X } from '@lucide/svelte';
  import { t } from '../lib/i18n/index.svelte';

  interface Props {
    open: boolean;
    title: string;
    testid?: string;
    wide?: boolean;
    children: Snippet;
    footer?: Snippet;
    onclose?: () => void;
  }
  let { open = $bindable(), title, testid, wide = false, children, footer, onclose }: Props = $props();

  let el: HTMLDialogElement | undefined = $state();
  const titleId = `modal-title-${Math.random().toString(36).slice(2, 8)}`;

  $effect(() => {
    if (!el) return;
    if (open && !el.open) el.showModal();
    else if (!open && el.open) el.close();
  });

  function handleClose() {
    open = false;
    onclose?.();
  }

  function backdrop(e: MouseEvent) {
    if (e.target === el) el?.close();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={el}
  class="modal"
  style={wide ? 'max-width: min(52rem, calc(100vw - 1.5rem))' : ''}
  aria-labelledby={titleId}
  data-testid={testid}
  onclose={handleClose}
  onclick={backdrop}
>
  {#if open}
    <div class="flex items-start justify-between gap-3 border-b border-line px-5 py-3">
      <h2 id={titleId} class="text-lg font-semibold">{title}</h2>
      <button type="button" class="btn btn-ghost btn-icon" aria-label={t('common.close')} onclick={() => el?.close()}>
        <X size={20} aria-hidden="true" />
      </button>
    </div>
    <div class="px-5 py-4">{@render children()}</div>
    {#if footer}
      <div class="flex flex-wrap justify-end gap-2 border-t border-line px-5 py-3">{@render footer()}</div>
    {/if}
  {/if}
</dialog>
