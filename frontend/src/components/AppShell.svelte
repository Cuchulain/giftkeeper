<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Archive, CalendarDays, ChartColumn, Ellipsis, Gift, House, Lightbulb, Plus, Settings, Users, WifiOff } from '@lucide/svelte';
  import { auth } from '../lib/auth.svelte';
  import { t } from '../lib/i18n/index.svelte';
  import { route, sectionOf } from '../lib/router.svelte';
  import { syncState } from '../lib/sync.svelte';
  import { ui } from '../lib/ui.svelte';
  import { lg } from '../lib/viewport.svelte';
  import Modal from './Modal.svelte';
  import ShortcutHelp from './ShortcutHelp.svelte';
  import SyncDialog from './SyncDialog.svelte';
  import SyncIndicator from './SyncIndicator.svelte';
  import Toasts from './Toasts.svelte';

  let { children }: { children: Snippet } = $props();

  const items = [
    { id: 'dashboard', path: '/', icon: House, label: 'nav.dashboard', primary: true },
    { id: 'events', path: '/events', icon: CalendarDays, label: 'nav.events', primary: true },
    { id: 'gifts', path: '/gifts', icon: Gift, label: 'nav.gifts', primary: true },
    { id: 'people', path: '/people', icon: Users, label: 'nav.people', primary: true },
    { id: 'ideas', path: '/ideas', icon: Lightbulb, label: 'nav.ideas', primary: false },
    { id: 'stats', path: '/stats', icon: ChartColumn, label: 'nav.stats', primary: false },
    { id: 'archive', path: '/archive', icon: Archive, label: 'nav.archive', primary: false },
    { id: 'settings', path: '/settings', icon: Settings, label: 'nav.settings', primary: false }
  ] as const;

  const section = $derived(sectionOf(route.name));
  const moreActive = $derived(items.some((i) => !i.primary && i.id === section));
  const showFab = $derived(['dashboard', 'gifts', 'events', 'people', 'ideas', 'gift'].includes(route.name));
</script>

<a
  href="#main"
  class="sr-only-focusable fixed top-2 left-2 z-[60] rounded-lg bg-primary px-4 py-2 text-on-primary"
  data-native
  onclick={(e) => {
    e.preventDefault();
    document.getElementById('main')?.focus();
  }}>{t('a11y.skip')}</a
>

<div class="min-h-dvh {lg.current ? 'lg:pl-[var(--sidebar-w)]' : ''}">
  {#if lg.current}
  <!-- Desktop sidebar -->
  <aside class="no-print fixed inset-y-0 left-0 z-30 flex w-[var(--sidebar-w)] flex-col border-r border-line bg-surface">
    <div class="flex items-center gap-2.5 px-5 pt-5 pb-4">
      <img src="/icon.svg" alt="" width="32" height="32" class="rounded-lg" />
      <span class="font-serif text-xl font-semibold">{t('app.name')}</span>
    </div>
    <nav aria-label={t('nav.main')} class="flex-1 space-y-0.5 overflow-y-auto px-3">
      {#each items as item (item.id)}
        {@const Icon = item.icon}
        {@const active = section === item.id}
        <a
          href={item.path}
          data-testid="nav-{item.id}"
          aria-current={active ? 'page' : undefined}
          class="flex min-h-11 items-center gap-3 rounded-xl px-3 py-2 text-[0.95rem] no-underline transition-colors hover:bg-surface-2 {active ? 'bg-primary-soft font-semibold text-primary-strong' : 'text-ink'}"
        >
          <Icon size={19} aria-hidden="true" />{t(item.label)}
        </a>
      {/each}
    </nav>
    <div class="space-y-2 border-t border-line p-4">
      <p class="truncate text-sm text-muted" data-testid="current-user">{auth.user?.display_name}</p>
      <div class="flex items-center gap-2">
        <SyncIndicator />
        <button type="button" class="btn btn-ghost btn-sm" aria-label={t('shortcuts.title')} onclick={() => (ui.helpOpen = true)}>?</button>
      </div>
    </div>
  </aside>
  {/if}

  <div class="flex min-h-dvh flex-col">
    <!-- Top bar -->
    <header class="no-print sticky top-0 z-20 flex items-center gap-3 border-b border-line bg-bg/90 px-4 py-2 backdrop-blur lg:px-8">
      {#if !lg.current}
        <a href="/" class="flex items-center gap-2 no-underline" aria-label={t('app.name')}>
          <img src="/icon.svg" alt="" width="28" height="28" class="rounded-md" />
          <span class="font-serif text-lg font-semibold text-ink">{t('app.name')}</span>
        </a>
      {/if}
      <div class="flex-1"></div>
      {#if !lg.current}<SyncIndicator compact />{/if}
      {#if lg.current}<a href="/gifts/new" class="btn btn-primary" data-testid="new-gift-button"><Plus size={18} aria-hidden="true" />{t('gift.new')}</a>{/if}
    </header>

    {#if syncState.status === 'offline' || auth.offlineStart}
      <div class="no-print flex items-center gap-2 bg-gold-soft px-4 py-2 text-sm text-gold lg:px-8" role="status" data-testid="offline-banner">
        <WifiOff size={16} aria-hidden="true" />{t('sync.offlineBanner')}
      </div>
    {/if}

    <main id="main" tabindex="-1" class="mx-auto w-full max-w-[88rem] flex-1 px-4 py-5 outline-none lg:px-8 lg:pb-10 {lg.current ? '' : 'pb-28'}">
      {@render children()}
    </main>
  </div>

  {#if !lg.current}
  <!-- Mobile bottom navigation: 4 primary items + "More" -->
  <nav aria-label={t('nav.main')} class="no-print fixed inset-x-0 bottom-0 z-30 grid grid-cols-5 border-t border-line bg-surface pb-[env(safe-area-inset-bottom)]">
    {#each items.filter((i) => i.primary) as item (item.id)}
      {@const Icon = item.icon}
      {@const active = section === item.id}
      <a
        href={item.path}
        data-testid="nav-{item.id}"
        aria-current={active ? 'page' : undefined}
        class="flex min-h-14 flex-col items-center justify-center gap-0.5 px-1 text-[0.7rem] no-underline {active ? 'font-semibold text-primary-strong' : 'text-muted'}"
      >
        <span class="rounded-full px-4 py-1 {active ? 'bg-primary-soft' : ''}"><Icon size={20} aria-hidden="true" /></span>
        {t(item.label)}
      </a>
    {/each}
    <button
      type="button"
      data-testid="nav-more"
      aria-haspopup="dialog"
      class="flex min-h-14 flex-col items-center justify-center gap-0.5 border-0 bg-transparent px-1 text-[0.7rem] {moreActive ? 'font-semibold text-primary-strong' : 'text-muted'}"
      onclick={() => (ui.moreOpen = true)}
    >
      <span class="rounded-full px-4 py-1 {moreActive ? 'bg-primary-soft' : ''}"><Ellipsis size={20} aria-hidden="true" /></span>
      {t('nav.more')}
    </button>
  </nav>
  {/if}

  {#if showFab && !lg.current}
    <a
      href="/gifts/new"
      class="no-print fixed right-4 bottom-[calc(4.75rem+env(safe-area-inset-bottom))] z-30 inline-flex size-14 items-center justify-center rounded-full bg-primary text-on-primary shadow-lg no-underline hover:bg-primary-strong hover:text-on-primary"
      aria-label={t('gift.new')}
      data-testid="fab-add-gift"
    >
      <Plus size={26} aria-hidden="true" />
    </a>
  {/if}
</div>

<Modal bind:open={ui.moreOpen} title={t('nav.more')} testid="more-dialog">
  <ul class="m-0 list-none space-y-1 p-0">
    {#each items.filter((i) => !i.primary) as item (item.id)}
      {@const Icon = item.icon}
      <li>
        <a
          href={item.path}
          data-testid="more-{item.id}"
          class="flex min-h-12 items-center gap-3 rounded-xl px-3 py-2 text-ink no-underline hover:bg-surface-2"
          onclick={() => (ui.moreOpen = false)}
        >
          <Icon size={20} aria-hidden="true" />{t(item.label)}
        </a>
      </li>
    {/each}
    <li>
      <a href="/seasons" class="flex min-h-12 items-center gap-3 rounded-xl px-3 py-2 text-ink no-underline hover:bg-surface-2" onclick={() => (ui.moreOpen = false)}>
        <CalendarDays size={20} aria-hidden="true" />{t('nav.seasons')}
      </a>
    </li>
  </ul>
</Modal>

<SyncDialog />
<ShortcutHelp />
<Toasts />

