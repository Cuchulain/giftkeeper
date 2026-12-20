<script lang="ts">
  import { CloudCheck, CloudOff, RefreshCw, TriangleAlert } from '@lucide/svelte';
  import { dataState } from '../lib/data.svelte';
  import { t } from '../lib/i18n/index.svelte';
  import { conflicts, syncState } from '../lib/sync.svelte';
  import { ui } from '../lib/ui.svelte';

  let { compact = false }: { compact?: boolean } = $props();

  const label = $derived(
    syncState.status === 'syncing'
      ? t('sync.syncing')
      : syncState.status === 'offline'
        ? t('sync.offline')
        : syncState.status === 'error'
          ? t('sync.error')
          : syncState.status === 'conflict'
            ? t('sync.conflictN', { n: conflicts.count })
            : dataState.pending > 0
              ? t('sync.waiting')
              : t('sync.idle')
  );
</script>

<button
  type="button"
  class="btn btn-sm"
  class:btn-danger={syncState.status === 'conflict' || syncState.status === 'error'}
  data-testid="sync-indicator"
  data-state={syncState.status}
  aria-haspopup="dialog"
  aria-label="{t('sync.title')}: {label}"
  onclick={() => (ui.syncOpen = true)}
>
  {#if syncState.status === 'syncing'}
    <RefreshCw size={16} class="animate-spin" aria-hidden="true" />
  {:else if syncState.status === 'offline'}
    <CloudOff size={16} aria-hidden="true" />
  {:else if syncState.status === 'error' || syncState.status === 'conflict'}
    <TriangleAlert size={16} aria-hidden="true" />
  {:else}
    <CloudCheck size={16} aria-hidden="true" />
  {/if}
  <span class:hidden={compact} class:sm:inline={compact}>{label}</span>
  {#if dataState.pending > 0}<span class="badge" data-testid="sync-pending-badge">{dataState.pending}</span>{/if}
</button>
<span class="sr-only" role="status" aria-live="polite">{label}</span>
