<script lang="ts">
  import { ApiError, isNetworkError } from '../lib/api';
  import { login } from '../lib/auth.svelte';
  import { getLocale, setLocale, t } from '../lib/i18n/index.svelte';
  import type { Locale } from '../lib/types';
  import { navigate, route } from '../lib/router.svelte';
  import Field from '../components/Field.svelte';

  let username = $state('');
  let password = $state('');
  let busy = $state(false);
  let error = $state<string | null>(null);
  const languages: [Locale, string][] = [
    ['cs', 'Čeština'],
    ['en', 'English']
  ];

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (busy) return;
    busy = true;
    error = null;
    try {
      await login(username.trim(), password);
      if (route.name === 'login') navigate('/', { replace: true });
    } catch (err) {
      if (isNetworkError(err)) error = t('login.offline');
      else if (err instanceof ApiError && err.status === 429)
        error = t('login.throttled', { s: err.retryAfter ?? 60 });
      else if (err instanceof ApiError && err.status === 401) error = t('login.invalid');
      else error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="mx-auto flex min-h-dvh max-w-md flex-col justify-center px-4 py-10">
  <div class="mb-6 flex items-center gap-3">
    <img src="/icon.svg" alt="" width="48" height="48" class="rounded-xl" />
    <div class="min-w-0 flex-1">
      <h1 class="text-3xl font-semibold">{t('app.name')}</h1>
      <p class="text-muted">{t('login.subtitle')}</p>
    </div>
    <div class="flex gap-1.5 self-start" role="radiogroup" aria-label={t('settings.language')}>
      {#each languages as [code, label] (code)}
        <button type="button" role="radio" lang={code} aria-checked={getLocale() === code} class="chip" class:active={getLocale() === code} data-testid="login-lang-{code}" onclick={() => setLocale(code)}>{label}</button>
      {/each}
    </div>
  </div>
  <main id="main" tabindex="-1" class="card card-pad outline-none">
    <h2 class="mb-4 text-xl font-semibold">{t('login.title')}</h2>
    <form class="space-y-4" onsubmit={submit} data-testid="login-form">
      <Field label={t('login.username')} id="login-username">
        <input id="login-username" class="input" autocomplete="username" autocapitalize="none" spellcheck="false" required bind:value={username} data-testid="login-username" />
      </Field>
      <Field label={t('login.password')} id="login-password">
        <input id="login-password" class="input" type="password" autocomplete="current-password" required bind:value={password} data-testid="login-password" />
      </Field>
      {#if error}<p class="field-error" role="alert" data-testid="login-error">{error}</p>{/if}
      <button type="submit" class="btn btn-primary w-full" disabled={busy} data-testid="login-submit">{t('login.submit')}</button>
    </form>
  </main>
</div>
