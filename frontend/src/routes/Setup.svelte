<script lang="ts">
  import { ApiError, isNetworkError } from '../lib/api';
  import { auth, setupAdmin } from '../lib/auth.svelte';
  import { getLocale, setLocale, t } from '../lib/i18n/index.svelte';
  import { navigate, route } from '../lib/router.svelte';
  import type { Locale } from '../lib/types';
  import Field from '../components/Field.svelte';

  let displayName = $state('');
  let username = $state('');
  let password = $state('');
  let confirm = $state('');
  let token = $state('');
  let locale = $state<Locale>(getLocale());
  let busy = $state(false);
  let error = $state<string | null>(null);
  let fields = $state<Record<string, string>>({});

  const mismatch = $derived(confirm !== '' && confirm !== password);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (busy || mismatch) return;
    busy = true;
    error = null;
    fields = {};
    try {
      await setupAdmin({
        username: username.trim(),
        display_name: displayName.trim(),
        password,
        locale,
        ...(auth.tokenRequired ? { setup_token: token } : {})
      });
      if (route.name === 'setup') navigate('/', { replace: true });
    } catch (err) {
      if (isNetworkError(err)) error = t('login.offline');
      else if (err instanceof ApiError) {
        fields = err.fields;
        error = err.status === 403 || err.status === 401 ? t('setup.badToken') : err.status === 409 ? t('setup.alreadyDone') : err.message;
      } else error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="mx-auto flex min-h-dvh max-w-lg flex-col justify-center px-4 py-10">
  <div class="mb-6 flex items-center gap-3">
    <img src="/icon.svg" alt="" width="48" height="48" class="rounded-xl" />
    <div>
      <h1 class="text-3xl font-semibold">{t('app.name')}</h1>
      <p class="text-muted">{t('setup.subtitle')}</p>
    </div>
  </div>
  <main id="main" tabindex="-1" class="card card-pad outline-none">
    <h2 class="mb-1 text-xl font-semibold">{t('setup.title')}</h2>
    <p class="mb-4 text-sm text-muted">{t('setup.intro')}</p>
    <form class="space-y-4" onsubmit={submit} data-testid="setup-form">
      <Field label={t('setup.displayName')} id="setup-display-name" error={fields.display_name} required>
        <input id="setup-display-name" class="input" autocomplete="name" required bind:value={displayName} data-testid="setup-display-name" />
      </Field>
      <Field label={t('login.username')} id="setup-username" error={fields.username} hint={t('setup.usernameHint')} required>
        <input id="setup-username" class="input" autocomplete="username" autocapitalize="none" spellcheck="false" required pattern={'[a-zA-Z0-9._\\-]{3,32}'} bind:value={username} data-testid="setup-username" />
      </Field>
      <Field label={t('login.password')} id="setup-password" error={fields.password} hint={t('setup.passwordHint')} required>
        <input id="setup-password" class="input" type="password" autocomplete="new-password" minlength="10" maxlength="256" required bind:value={password} data-testid="setup-password" />
      </Field>
      <Field label={t('setup.confirm')} id="setup-confirm" error={mismatch ? t('setup.mismatch') : null} required>
        <input id="setup-confirm" class="input" type="password" autocomplete="new-password" required bind:value={confirm} data-testid="setup-confirm" />
      </Field>
      {#if auth.tokenRequired}
        <Field label={t('setup.token')} id="setup-token" hint={t('setup.tokenHint')} required>
          <input id="setup-token" class="input" autocomplete="off" required bind:value={token} data-testid="setup-token" />
        </Field>
      {/if}
      <fieldset>
        <legend class="label">{t('settings.language')}</legend>
        <div class="flex gap-4">
          <label class="flex items-center gap-2"><input type="radio" name="locale" value="cs" bind:group={locale} onchange={() => setLocale('cs')} />Čeština</label>
          <label class="flex items-center gap-2"><input type="radio" name="locale" value="en" bind:group={locale} onchange={() => setLocale('en')} />English</label>
        </div>
      </fieldset>
      {#if error}<p class="field-error" role="alert" data-testid="setup-error">{error}</p>{/if}
      <button type="submit" class="btn btn-primary w-full" disabled={busy || mismatch} data-testid="setup-submit">{t('setup.submit')}</button>
    </form>
  </main>
</div>
