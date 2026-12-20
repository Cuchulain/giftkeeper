<script lang="ts">
  import { fieldLabel, formatFieldValue, recordTitle } from '../lib/format';
  import { formatDateTime } from '../lib/dates';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { dataState } from '../lib/data.svelte';
  import { conflicts, discardParked, resolveConflict, syncNow, syncState } from '../lib/sync.svelte';
  import { ui } from '../lib/ui.svelte';
  import type { OutboxEntry } from '../lib/types';
  import Modal from './Modal.svelte';

  let choices = $state<Record<string, 'mine' | 'theirs'>>({});
  let busy = $state(false);

  const statusText = $derived(
    syncState.status === 'syncing'
      ? t('sync.syncing')
      : syncState.status === 'offline'
        ? t('sync.offline')
        : syncState.status === 'error'
          ? t('sync.error')
          : syncState.status === 'conflict'
            ? t('sync.conflict')
            : t('sync.idle')
  );

  const choiceKey = (n: number, field: string) => `${n}:${field}`;
  const choiceOf = (n: number, field: string) => choices[choiceKey(n, field)] ?? 'mine';

  async function apply(entry: OutboxEntry) {
    busy = true;
    try {
      const out: Record<string, 'mine' | 'theirs'> = {};
      if (entry.action === 'delete') out.__delete = choiceOf(entry.n as number, '__delete');
      else for (const c of entry.conflict ?? []) out[c.field] = choiceOf(entry.n as number, c.field);
      await resolveConflict(entry.n as number, out);
    } finally {
      busy = false;
    }
  }

  async function discard(entry: OutboxEntry) {
    busy = true;
    try {
      await discardParked(entry.n as number);
    } finally {
      busy = false;
    }
  }
</script>

<Modal bind:open={ui.syncOpen} title={t('sync.title')} testid="sync-dialog" wide>
  <div class="space-y-4">
    <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
      <dt class="text-muted">{t('sync.status')}</dt>
      <dd data-testid="sync-dialog-status">{statusText}</dd>
      <dt class="text-muted">{t('sync.lastSync')}</dt>
      <dd>{syncState.lastSync ? formatDateTime(syncState.lastSync, intlLocale()) : t('sync.never')}</dd>
      <dt class="text-muted">{t('sync.pending')}</dt>
      <dd data-testid="sync-pending">{dataState.pending}</dd>
    </dl>
    {#if syncState.error}<p class="text-sm text-danger" role="alert">{syncState.error}</p>{/if}

    <button type="button" class="btn btn-primary" data-testid="sync-now" disabled={syncState.status === 'syncing'} onclick={() => syncNow()}>
      {t('sync.now')}
    </button>

    {#if conflicts.count > 0}
      <section aria-labelledby="conflicts-h" class="space-y-3">
        <h3 id="conflicts-h" class="text-base font-semibold">{t('conflict.title')}</h3>
        <p class="text-sm text-muted">{t('conflict.intro')}</p>
        {#each conflicts.items as entry (entry.n)}
          {@const n = entry.n as number}
          <div class="card card-pad space-y-3" data-testid="conflict-item">
            <h4 class="font-semibold">{recordTitle(entry.entity, entry.id)} <span class="badge ml-1">{t(`entity.${entry.entity}`)}</span></h4>
            {#if entry.rejected}
              <p class="text-sm" role="alert">{t('conflict.rejected')}: {entry.rejected.message}</p>
              <button type="button" class="btn btn-sm" data-testid="conflict-discard-{n}" disabled={busy} onclick={() => discard(entry)}>
                {t('conflict.discard')}
              </button>
            {:else if entry.action === 'delete'}
              <p class="text-sm">{t('conflict.deleteChanged')}</p>
              <div class="space-y-1">
                <label class="flex items-center gap-2">
                  <input type="radio" name="c{n}-del" checked={choiceOf(n, '__delete') === 'mine'} onchange={() => (choices[choiceKey(n, '__delete')] = 'mine')} data-testid="conflict-choice-delete-mine" />
                  {t('conflict.deleteAnyway')}
                </label>
                <label class="flex items-center gap-2">
                  <input type="radio" name="c{n}-del" checked={choiceOf(n, '__delete') === 'theirs'} onchange={() => (choices[choiceKey(n, '__delete')] = 'theirs')} data-testid="conflict-choice-delete-theirs" />
                  {t('conflict.keep')}
                </label>
              </div>
            {:else}
              {#each entry.conflict ?? [] as c (c.field)}
                <fieldset class="rounded-xl border border-line p-3">
                  <legend class="px-1 text-sm font-semibold">{fieldLabel(c.field)}</legend>
                  <div class="grid gap-2 sm:grid-cols-2">
                    <label class="flex cursor-pointer items-start gap-2 rounded-lg border border-line p-2 has-[:checked]:border-primary has-[:checked]:bg-primary-soft">
                      <input type="radio" class="mt-1" name="c{n}-{c.field}" checked={choiceOf(n, c.field) === 'mine'} onchange={() => (choices[choiceKey(n, c.field)] = 'mine')} data-testid="conflict-choice-{c.field}-mine" />
                      <span><span class="block text-xs text-muted">{t('conflict.mine')}</span>{formatFieldValue(c.field, c.mine)}</span>
                    </label>
                    <label class="flex cursor-pointer items-start gap-2 rounded-lg border border-line p-2 has-[:checked]:border-primary has-[:checked]:bg-primary-soft">
                      <input type="radio" class="mt-1" name="c{n}-{c.field}" checked={choiceOf(n, c.field) === 'theirs'} onchange={() => (choices[choiceKey(n, c.field)] = 'theirs')} data-testid="conflict-choice-{c.field}-theirs" />
                      <span><span class="block text-xs text-muted">{t('conflict.theirs')}</span>{formatFieldValue(c.field, c.theirs)}</span>
                    </label>
                  </div>
                </fieldset>
              {/each}
            {/if}
            {#if !entry.rejected}
              <button type="button" class="btn btn-primary btn-sm" data-testid="conflict-apply-{n}" disabled={busy} onclick={() => apply(entry)}>
                {t('conflict.apply')}
              </button>
            {/if}
          </div>
        {/each}
      </section>
    {/if}
  </div>
</Modal>
