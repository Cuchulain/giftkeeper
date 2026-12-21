<script lang="ts">
  import { Download, Upload } from '@lucide/svelte';
  import { ApiError, download, isNetworkError, patch, saveBlob, upload } from '../../lib/api';
  import { setCurrency } from '../../lib/currency.svelte';
  import { today } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { createModel } from '../../lib/readmodels.svelte';
  import { toast } from '../../lib/toast.svelte';
  import type { Locale, Settings } from '../../lib/types';
  import Modal from '../Modal.svelte';
  import SettingsSection from './SettingsSection.svelte';

  const settings = createModel<Settings>(() => '/settings');
  let busy = $state(false);
  let staged = $state(false);
  let pendingFile = $state<File | null>(null);
  let confirmOpen = $state(false);

  async function backup() {
    busy = true;
    try {
      const { blob, filename } = await download('/admin/backup');
      saveBlob(blob, filename ?? `giftkeeper-backup-${today()}.tar.gz`);
    } catch (e) {
      toast(isNetworkError(e) ? t('common.needsOnline') : e instanceof Error ? e.message : String(e), 'error');
    } finally {
      busy = false;
    }
  }

  function pick(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    input.value = '';
    if (!f) return;
    pendingFile = f;
    confirmOpen = true;
  }

  async function restore() {
    const f = pendingFile;
    if (!f) return;
    confirmOpen = false;
    busy = true;
    try {
      await upload('/admin/restore', 'file', f);
      staged = true;
      toast(t('backup.staged'), 'success');
    } catch (e) {
      toast(isNetworkError(e) ? t('common.needsOnline') : e instanceof ApiError ? e.message : String(e), 'error');
    } finally {
      busy = false;
      pendingFile = null;
    }
  }

  async function changeCurrency(code: string) {
    try {
      const saved = await patch<Settings>('/settings', { currency: code });
      await setCurrency(saved.currency);
      await settings.reload();
      toast(t('settings.saved'), 'success');
    } catch (e) {
      toast(e instanceof ApiError ? e.message : t('common.needsOnline'), 'error');
      await settings.reload();
    }
  }

  async function setDefaultLocale(l: Locale) {
    try {
      await patch('/settings', { default_locale: l });
      await settings.reload();
      toast(t('settings.saved'), 'success');
    } catch (e) {
      toast(e instanceof ApiError ? e.message : t('common.needsOnline'), 'error');
    }
  }
</script>

<SettingsSection id="admin" title={t('backup.title')} intro={t('backup.intro')} testid="settings-backup">
  <div class="flex flex-wrap gap-2">
    <button type="button" class="btn" disabled={busy} onclick={backup} data-testid="backup-download"><Download size={16} aria-hidden="true" />{t('backup.download')}</button>
    <label class="btn cursor-pointer" class:opacity-60={busy}>
      <Upload size={16} aria-hidden="true" />{t('backup.restore')}
      <input type="file" accept=".gz,.tgz,application/gzip,application/x-gzip" class="sr-only" disabled={busy} onchange={pick} data-testid="backup-restore-input" />
    </label>
  </div>
  {#if staged}
    <p class="rounded-xl border border-gold bg-gold-soft p-3 text-sm text-gold" role="status" data-testid="restore-staged">{t('backup.stagedLong')}</p>
  {/if}

  <div class="border-t border-line pt-3">
    <h3 class="mb-1 text-base font-semibold">{t('backup.server')}</h3>
    {#if settings.data}
      <dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
        <dt class="text-muted">{t('backup.currency')}</dt>
        <dd>
          <select class="select !w-auto" value={settings.data.currency} aria-label={t('backup.currency')} aria-describedby="currency-hint" onchange={(e) => changeCurrency(e.currentTarget.value)} data-testid="settings-currency">
            {#each settings.data.currencies as code (code)}<option value={code}>{code}</option>{/each}
          </select>
          <p id="currency-hint" class="hint mt-1">{t('backup.currencyHint')}</p>
        </dd>
        <dt class="text-muted">{t('backup.timezone')}</dt><dd>{settings.data.timezone}</dd>
        <dt class="text-muted">{t('backup.defaultLocale')}</dt>
        <dd>
          <select class="select !w-auto" value={settings.data.default_locale} aria-label={t('backup.defaultLocale')} onchange={(e) => setDefaultLocale(e.currentTarget.value as Locale)}>
            <option value="cs">Čeština</option><option value="en">English</option>
          </select>
        </dd>
      </dl>
    {/if}
  </div>
</SettingsSection>

<Modal bind:open={confirmOpen} title={t('backup.confirmTitle')} testid="restore-confirm">
  <p>{t('backup.confirmText', { name: pendingFile?.name ?? '' })}</p>
  {#snippet footer()}
    <button type="button" class="btn" onclick={() => (confirmOpen = false)}>{t('common.cancel')}</button>
    <button type="button" class="btn btn-danger" onclick={restore} data-testid="restore-confirm-button">{t('backup.restore')}</button>
  {/snippet}
</Modal>
