<script lang="ts">
  import { ApiError, patch } from '../../lib/api';
  import { auth, updateUser } from '../../lib/auth.svelte';
  import { setLocale, t } from '../../lib/i18n/index.svelte';
  import { setTheme, theme, type ThemePref } from '../../lib/theme.svelte';
  import { toast } from '../../lib/toast.svelte';
  import type { Locale, User } from '../../lib/types';
  import Field from '../Field.svelte';
  import SettingsSection from './SettingsSection.svelte';

  let displayName = $state(auth.user?.display_name ?? '');
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function saveName(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = null;
    try {
      updateUser(await patch<User>('/me', { display_name: displayName.trim() }));
      toast(t('settings.saved'), 'success');
    } catch (err) {
      error = err instanceof ApiError ? err.message : t('common.needsOnline');
    } finally {
      busy = false;
    }
  }

  async function setLanguage(locale: Locale) {
    try {
      updateUser(await patch<User>('/me', { locale }));
    } catch {
      // Offline: the language still changes locally for this device.
      setLocale(locale);
    }
  }

  const themes: { id: ThemePref; label: 'settings.theme.system' | 'settings.theme.light' | 'settings.theme.dark' }[] = [
    { id: 'system', label: 'settings.theme.system' },
    { id: 'light', label: 'settings.theme.light' },
    { id: 'dark', label: 'settings.theme.dark' }
  ];
</script>

<SettingsSection id="profile" title={t('settings.profile')}>
  <form class="space-y-3" onsubmit={saveName}>
    <Field label={t('settings.displayName')} id="set-name" error={error}>
      <input id="set-name" class="input" bind:value={displayName} maxlength="200" required data-testid="profile-name" />
    </Field>
    <p class="text-sm text-muted">{t('settings.username')}: <strong>{auth.user?.username}</strong> · {auth.user?.role === 'admin' ? t('settings.roleAdmin') : t('settings.roleMember')}</p>
    <button type="submit" class="btn btn-primary" disabled={busy} data-testid="profile-save">{t('common.save')}</button>
  </form>
</SettingsSection>

<SettingsSection id="appearance" title={t('settings.appearance')}>
  <fieldset>
    <legend class="label">{t('settings.language')}</legend>
    <div class="flex gap-2" role="radiogroup" aria-label={t('settings.language')}>
      {#each [['cs', 'Čeština'], ['en', 'English']] as [code, label] (code)}
        <button type="button" role="radio" aria-checked={auth.user?.locale === code} class="chip" class:active={auth.user?.locale === code} data-testid="lang-{code}" onclick={() => setLanguage(code as Locale)}>{label}</button>
      {/each}
    </div>
  </fieldset>
  <fieldset>
    <legend class="label">{t('settings.theme')}</legend>
    <div class="flex flex-wrap gap-2" role="radiogroup" aria-label={t('settings.theme')}>
      {#each themes as th (th.id)}
        <button type="button" role="radio" aria-checked={theme.pref === th.id} class="chip" class:active={theme.pref === th.id} data-testid="theme-{th.id}" onclick={() => setTheme(th.id)}>{t(th.label)}</button>
      {/each}
    </div>
  </fieldset>
</SettingsSection>
