<script lang="ts">
  import { Download, Printer, Upload } from '@lucide/svelte';
  import { ApiError, download, isNetworkError, post, saveBlob } from '../../lib/api';
  import { today } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { syncNow } from '../../lib/sync.svelte';
  import { toast } from '../../lib/toast.svelte';
  import SettingsSection from './SettingsSection.svelte';

  let importResult = $state<{ created: number; updated: number; skipped: number } | null>(null);
  let busy = $state(false);

  async function exportFile(path: string, fallback: string) {
    busy = true;
    try {
      const { blob, filename } = await download(path);
      saveBlob(blob, filename ?? fallback);
    } catch (e) {
      toast(isNetworkError(e) ? t('common.needsOnline') : e instanceof Error ? e.message : String(e), 'error');
    } finally {
      busy = false;
    }
  }

  async function onImport(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    busy = true;
    importResult = null;
    try {
      const doc: unknown = JSON.parse(await file.text());
      importResult = await post<{ created: number; updated: number; skipped: number }>('/import/data.json', doc);
      toast(t('settings.importDone'), 'success');
      await syncNow();
    } catch (err) {
      toast(err instanceof SyntaxError ? t('settings.importInvalid') : isNetworkError(err) ? t('common.needsOnline') : err instanceof ApiError ? err.message : String(err), 'error');
    } finally {
      busy = false;
      input.value = '';
    }
  }
</script>

<SettingsSection id="data" title={t('settings.data')} intro={t('settings.dataIntro')}>
  <div class="flex flex-wrap gap-2">
    <button type="button" class="btn" disabled={busy} onclick={() => exportFile('/export/gifts.csv', `giftkeeper-gifts-${today()}.csv`)} data-testid="export-csv"><Download size={16} aria-hidden="true" />{t('settings.exportCsv')}</button>
    <button type="button" class="btn" disabled={busy} onclick={() => exportFile('/export/data.json', `giftkeeper-export-${today()}.json`)} data-testid="export-json"><Download size={16} aria-hidden="true" />{t('settings.exportJson')}</button>
    <label class="btn cursor-pointer" class:opacity-60={busy}>
      <Upload size={16} aria-hidden="true" />{t('settings.importJson')}
      <input type="file" accept="application/json,.json" class="sr-only" disabled={busy} onchange={onImport} data-testid="import-json" />
    </label>
  </div>
  {#if importResult}
    <p class="text-sm" role="status" data-testid="import-result">{t('settings.importResult', { created: importResult.created, updated: importResult.updated, skipped: importResult.skipped })}</p>
  {/if}
  <p class="text-sm text-muted">{t('settings.printViews')}</p>
  <div class="flex flex-wrap gap-2">
    <a href="/print/gifts" class="btn" data-testid="print-gifts-link"><Printer size={16} aria-hidden="true" />{t('print.giftsTitle')}</a>
    <a href="/print/shopping" class="btn" data-testid="print-shopping-link"><Printer size={16} aria-hidden="true" />{t('print.shoppingTitle')}</a>
  </div>
</SettingsSection>
