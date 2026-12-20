<script lang="ts">
  import { onMount } from 'svelte';
  import AppShell from './components/AppShell.svelte';
  import { auth, initAuth } from './lib/auth.svelte';
  import { dataState } from './lib/data.svelte';
  import { t } from './lib/i18n/index.svelte';
  import { back, navigate, route, router, startRouter, type RouteName } from './lib/router.svelte';
  import { ShortcutMachine, isTypingTarget } from './lib/shortcuts';
  import { ui } from './lib/ui.svelte';
  import { initTheme } from './lib/theme.svelte';
  import Archive from './routes/Archive.svelte';
  import Dashboard from './routes/Dashboard.svelte';
  import Events from './routes/Events.svelte';
  import GiftFormPage from './routes/GiftFormPage.svelte';
  import Gifts from './routes/Gifts.svelte';
  import Ideas from './routes/Ideas.svelte';
  import Login from './routes/Login.svelte';
  import People from './routes/People.svelte';
  import PrintGifts from './routes/PrintGifts.svelte';
  import PrintShopping from './routes/PrintShopping.svelte';
  import SeasonOverview from './routes/SeasonOverview.svelte';
  import Seasons from './routes/Seasons.svelte';
  import Settings from './routes/Settings.svelte';
  import Setup from './routes/Setup.svelte';
  import Share from './routes/Share.svelte';
  import Stats from './routes/Stats.svelte';

  const titles: Partial<Record<RouteName, Parameters<typeof t>[0]>> = {
    dashboard: 'nav.dashboard',
    events: 'nav.events',
    event: 'nav.events',
    seasons: 'nav.seasons',
    season: 'nav.seasons',
    gifts: 'nav.gifts',
    gift: 'nav.gifts',
    gift_new: 'gift.new',
    gift_edit: 'gift.edit',
    people: 'nav.people',
    person: 'nav.people',
    ideas: 'nav.ideas',
    stats: 'nav.stats',
    archive: 'nav.archive',
    settings: 'nav.settings',
    share: 'share.title',
    print_gifts: 'print.giftsTitle',
    print_shopping: 'print.shoppingTitle'
  };

  const isPrint = $derived(route.name === 'print_gifts' || route.name === 'print_shopping');
  const ready = $derived(auth.status === 'authenticated' && dataState.ready);

  onMount(() => {
    initTheme();
    const stopRouter = startRouter();
    void initAuth();

    const machine = new ShortcutMachine();
    const onKey = (e: KeyboardEvent) => {
      if (auth.status !== 'authenticated') return;
      const action = machine.handle({
        key: e.key,
        ctrl: e.ctrlKey,
        meta: e.metaKey,
        alt: e.altKey,
        typing: isTypingTarget(e.target),
        now: Date.now()
      });
      if (!action) return;
      switch (action.type) {
        case 'navigate':
          e.preventDefault();
          navigate(action.to);
          break;
        case 'search': {
          e.preventDefault();
          const focus = () => document.querySelector<HTMLInputElement>('[data-testid="gift-search"]')?.focus();
          if (route.name !== 'gifts' && route.name !== 'gift') {
            navigate('/gifts');
            window.setTimeout(focus, 60);
          } else focus();
          break;
        }
        case 'help':
          ui.helpOpen = true;
          break;
        case 'escape': {
          if (document.querySelector('dialog[open]') || document.querySelector(':popover-open')) return;
          const n = route.name;
          if (n === 'gift') navigate('/gifts');
          else if (n === 'event') navigate('/events');
          else if (n === 'person') navigate('/people');
          else if (n === 'gift_new' || n === 'gift_edit') back('/gifts');
          break;
        }
      }
    };
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('keydown', onKey);
      stopRouter();
    };
  });

  // Page title and focus handling on navigation (not on first render).
  let firstNav = true;
  $effect(() => {
    void router.nav;
    const key = titles[route.name];
    document.title = key ? `${t(key)} · GiftKeeper` : 'GiftKeeper';
    if (firstNav) {
      firstNav = false;
      return;
    }
    window.scrollTo(0, 0);
    document.getElementById('main')?.focus({ preventScroll: true });
  });

  // Redirect away from login/setup once authenticated.
  $effect(() => {
    if (auth.status === 'authenticated' && (route.name === 'login' || route.name === 'setup')) navigate('/', { replace: true });
  });
</script>

{#if auth.status === 'loading' || (auth.status === 'authenticated' && !ready)}
  <div class="flex min-h-dvh items-center justify-center text-muted" role="status" aria-live="polite">{t('common.loading')}</div>
{:else if auth.status === 'needs_setup'}
  <Setup />
{:else if auth.status === 'anonymous'}
  <Login />
{:else if isPrint}
  {#if route.name === 'print_gifts'}<PrintGifts />{:else}<PrintShopping />{/if}
{:else}
  <AppShell>
    {#if route.name === 'dashboard'}
      <Dashboard />
    {:else if route.name === 'events'}
      <Events />
    {:else if route.name === 'event'}
      <Events eventId={route.params.id} />
    {:else if route.name === 'seasons'}
      <Seasons />
    {:else if route.name === 'season'}
      <SeasonOverview seasonId={route.params.id ?? ''} />
    {:else if route.name === 'gifts'}
      <Gifts />
    {:else if route.name === 'gift'}
      <Gifts giftId={route.params.id} />
    {:else if route.name === 'gift_new'}
      <GiftFormPage />
    {:else if route.name === 'gift_edit'}
      <GiftFormPage giftId={route.params.id} />
    {:else if route.name === 'people'}
      <People />
    {:else if route.name === 'person'}
      <People personId={route.params.id} />
    {:else if route.name === 'ideas'}
      <Ideas />
    {:else if route.name === 'stats'}
      <Stats />
    {:else if route.name === 'archive'}
      <Archive />
    {:else if route.name === 'settings'}
      <Settings />
    {:else if route.name === 'share'}
      <Share />
    {:else}
      <div class="card card-pad text-center">
        <h1 class="text-2xl font-semibold">{t('notfound.title')}</h1>
        <p class="mt-2"><a href="/">{t('notfound.back')}</a></p>
      </div>
    {/if}
  </AppShell>
{/if}
