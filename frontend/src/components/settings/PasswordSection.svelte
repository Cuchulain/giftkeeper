<script lang="ts">
  import { ApiError, post } from '../../lib/api';
  import { t } from '../../lib/i18n/index.svelte';
  import { toast } from '../../lib/toast.svelte';
  import Field from '../Field.svelte';
  import SettingsSection from './SettingsSection.svelte';

  let current = $state('');
  let next = $state('');
  let confirm = $state('');
  let busy = $state(false);
  let error = $state<string | null>(null);
  const mismatch = $derived(confirm !== '' && confirm !== next);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (mismatch) return;
    busy = true;
    error = null;
    try {
      await post('/auth/password', { current_password: current, new_password: next });
      toast(t('settings.passwordChanged'), 'success');
      current = next = confirm = '';
    } catch (err) {
      error = err instanceof ApiError ? (err.status === 401 || err.status === 403 ? t('settings.passwordWrong') : err.fields.new_password ? t('setup.passwordHint') : err.message) : t('common.needsOnline');
    } finally {
      busy = false;
    }
  }
</script>

<SettingsSection id="password" title={t('settings.password')} intro={t('settings.passwordIntro')}>
  <form class="grid max-w-md gap-3" onsubmit={submit} data-testid="password-form">
    <Field label={t('settings.currentPassword')} id="pw-cur"><input id="pw-cur" class="input" type="password" autocomplete="current-password" required bind:value={current} data-testid="pw-current" /></Field>
    <Field label={t('settings.newPassword')} id="pw-new" hint={t('setup.passwordHint')}><input id="pw-new" class="input" type="password" autocomplete="new-password" minlength="10" maxlength="256" required bind:value={next} data-testid="pw-new" /></Field>
    <Field label={t('setup.confirm')} id="pw-conf" error={mismatch ? t('setup.mismatch') : null}><input id="pw-conf" class="input" type="password" autocomplete="new-password" required bind:value={confirm} data-testid="pw-confirm" /></Field>
    {#if error}<p class="field-error" role="alert">{error}</p>{/if}
    <div><button type="submit" class="btn btn-primary" disabled={busy || mismatch} data-testid="pw-submit">{t('settings.changePassword')}</button></div>
  </form>
</SettingsSection>
