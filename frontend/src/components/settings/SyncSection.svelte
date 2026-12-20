<script lang="ts">
  import { dataState } from '../../lib/data.svelte';
  import { formatDateTime } from '../../lib/dates';
  import { intlLocale, t } from '../../lib/i18n/index.svelte';
  import { conflicts, syncNow, syncState } from '../../lib/sync.svelte';
  import { ui } from '../../lib/ui.svelte';
  import SettingsSection from './SettingsSection.svelte';
</script>

<SettingsSection id="sync" title={t('sync.title')}>
  <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
    <dt class="text-muted">{t('sync.status')}</dt><dd data-testid="settings-sync-status">{t(`sync.state.${syncState.status}`)}</dd>
    <dt class="text-muted">{t('sync.lastSync')}</dt><dd>{syncState.lastSync ? formatDateTime(syncState.lastSync, intlLocale()) : t('sync.never')}</dd>
    <dt class="text-muted">{t('sync.pending')}</dt><dd data-testid="settings-sync-pending">{dataState.pending}</dd>
  </dl>
  {#if syncState.error}<p class="text-sm text-danger" role="alert">{syncState.error}</p>{/if}
  <div class="flex flex-wrap gap-2">
    <button type="button" class="btn btn-primary" disabled={syncState.status === 'syncing'} onclick={() => syncNow()} data-testid="settings-sync-now">{t('sync.now')}</button>
    {#if conflicts.count > 0}<button type="button" class="btn btn-danger" onclick={() => (ui.syncOpen = true)} data-testid="settings-open-conflicts">{t('sync.conflictN', { n: conflicts.count })}</button>{/if}
  </div>
</SettingsSection>
