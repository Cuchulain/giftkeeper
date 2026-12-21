<script lang="ts">
  import { CalendarDays, TriangleAlert, UserX } from '@lucide/svelte';
  import { auth } from '../lib/auth.svelte';
  import { dataState, isPending } from '../lib/data.svelte';
  import { daysUntil, formatDate, formatDateLong, formatDateTime, today } from '../lib/dates';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { countdownLabel } from '../lib/labels';
  import { createModel } from '../lib/readmodels.svelte';
  import { formatMoney } from '../lib/money';
  import type { Dashboard, SeasonOverview } from '../lib/types';
  import { eventName, personName, view } from '../lib/view.svelte';
  import BudgetBlock from '../components/BudgetBlock.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import GiftRefList from '../components/GiftRefList.svelte';
  import Icon from '../components/Icon.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import ProgressBar from '../components/ProgressBar.svelte';
  import QuickAddGift from '../components/QuickAddGift.svelte';
  import SeasonCoverage from '../components/SeasonCoverage.svelte';

  const model = createModel<Dashboard>(() => '/dashboard');
  const d = $derived(model.data);
  const seasonId = $derived(d?.season?.season.id ?? null);
  // A season created offline is not on the server yet; its overview is loaded after the sync.
  const coverage = createModel<SeasonOverview>(() => (seasonId && !isPending('season', seasonId) ? `/seasons/${seasonId}/overview` : null));
  const empty = $derived(dataState.ready && view.events.length === 0 && view.people.length === 0 && view.gifts.length === 0);

  function overBudgetLabel(o: Dashboard['over_budget'][number]): string {
    const over = formatMoney(o.expected - o.budget, intlLocale());
    switch (o.scope) {
      case 'event':
        return t('dashboard.over.event', { name: eventName(o.id), amount: over });
      case 'season':
        return t('dashboard.over.season', { name: view.seasons.find((s) => s.id === o.id)?.name ?? '…', amount: over });
      case 'year':
        return t('dashboard.over.year', { year: o.id, amount: over });
      case 'person':
        return t('dashboard.over.person', { name: personName(o.id), event: o.event_id ? eventName(o.event_id) : '', amount: over });
    }
  }
</script>

<PageHeader title={t('dashboard.greeting', { name: auth.user?.display_name ?? '' })} subtitle={formatDateLong(today(), intlLocale())} />

{#if model.stale && model.at}
  <p class="mb-4 rounded-xl bg-gold-soft px-4 py-2 text-sm text-gold" role="status" data-testid="stale-banner">{t('common.staleData', { time: formatDateTime(model.at, intlLocale()) })}</p>
{/if}

{#if empty}
  <EmptyState title={t('dashboard.welcomeTitle')} text={t('dashboard.welcomeText')}>
    <a href="/people" class="btn btn-primary">{t('dashboard.addPeople')}</a>
    <a href="/events" class="btn">{t('dashboard.addEvent')}</a>
  </EmptyState>
{:else if !d}
  <p class="text-muted" role="status">{model.error ? t('common.loadError') : t('common.loading')}</p>
{:else}
  <div class="space-y-6">
    {#if d.over_budget.length > 0}
      <section class="rounded-2xl border border-danger bg-danger-soft p-4" aria-labelledby="ob-h" data-testid="over-budget">
        <h2 id="ob-h" class="mb-1 flex items-center gap-2 text-base font-semibold text-danger"><TriangleAlert size={18} aria-hidden="true" />{t('dashboard.overBudget')}</h2>
        <ul class="m-0 list-disc pl-5 text-sm">
          {#each d.over_budget as o (o.scope + o.id + (o.event_id ?? ''))}<li>{overBudgetLabel(o)}</li>{/each}
        </ul>
      </section>
    {/if}

    <section aria-labelledby="ue-h">
      <h2 id="ue-h" class="mb-3 text-xl font-semibold">{t('dashboard.upcoming')}</h2>
      {#if d.upcoming_events.length === 0}
        <EmptyState title={t('dashboard.noUpcoming')}><a href="/events" class="btn btn-primary">{t('events.new')}</a></EmptyState>
      {:else}
        <ul class="m-0 grid list-none gap-4 p-0 md:grid-cols-2 xl:grid-cols-3" data-testid="upcoming-events">
          {#each d.upcoming_events as u (u.event.id)}
            {@const days = daysUntil(u.event.date)}
            <li class="card card-pad space-y-3" data-testid="upcoming-event" data-event-id={u.event.id}>
              <div class="flex items-start gap-3">
                <span class="flex size-10 shrink-0 items-center justify-center rounded-xl text-white" style="background:{u.event.color}" aria-hidden="true"><Icon name={u.event.icon} size={20} /></span>
                <div class="min-w-0 flex-1">
                  <h3 class="truncate text-base font-semibold"><a href="/events/{u.event.id}" class="text-ink no-underline hover:underline">{u.event.name}</a></h3>
                  <p class="text-sm text-muted">{formatDate(u.event.date, intlLocale())}</p>
                </div>
                <span class="badge" class:badge-gold={days >= 0 && days <= 14} data-testid="countdown">{countdownLabel(days)}</span>
              </div>
              <div>
                <div class="mb-1 flex justify-between text-sm"><span>{t('dashboard.progress')}</span><span class="font-medium">{u.gifts_ready}/{u.gifts_total}</span></div>
                <ProgressBar value={u.gifts_ready} max={Math.max(u.gifts_total, 1)} label={t('dashboard.progress')} />
              </div>
              {#if u.money.budget !== null}
                <div>
                  <div class="mb-1 flex justify-between text-sm">
                    <span>{t('budget.budget')}</span>
                    <span class="font-medium" class:text-danger={u.money.over_budget}>{formatMoney(u.money.expected, intlLocale())} / {formatMoney(u.money.budget, intlLocale())}</span>
                  </div>
                  <ProgressBar value={u.money.expected} max={u.money.budget} over={u.money.over_budget} label={t('budget.budget')} />
                  {#if u.money.over_budget}<p class="mt-1 text-xs font-semibold text-danger">{t('budget.over', { amount: formatMoney(u.money.expected - u.money.budget, intlLocale()) })}</p>{/if}
                </div>
              {:else}
                <p class="text-sm text-muted">{t('finance.expected')}: <span class="font-medium text-ink">{formatMoney(u.money.expected, intlLocale())}</span></p>
              {/if}
              {#if u.recipients_without_gift > 0}
                <p class="flex items-center gap-1.5 text-sm text-danger"><UserX size={15} aria-hidden="true" />{t('dashboard.withoutGift', { n: u.recipients_without_gift })}</p>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    {#if d.season}
      <section aria-labelledby="cov-h" data-testid="dashboard-coverage">
        <div class="mb-3 flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
          <h2 id="cov-h" class="text-xl font-semibold">{t('dashboard.coverage', { name: d.season.season.name })}</h2>
          <a href="/seasons/{d.season.season.id}" class="text-sm">{t('dashboard.coverageFull')}</a>
        </div>
        {#if coverage.data}
          <SeasonCoverage overview={coverage.data} showCaption={false} level={3} />
        {:else}
          <p class="text-sm text-muted" role="status">{coverage.error ? t('common.loadError') : t('common.loading')}</p>
        {/if}
      </section>
    {/if}

    <section aria-labelledby="bud-h" class="card card-pad grid gap-6 md:grid-cols-2">
      <h2 id="bud-h" class="sr-only">{t('dashboard.budgets')}</h2>
      <BudgetBlock label={t('dashboard.yearBudget', { year: d.year.year })} line={d.year.money} testid="year-budget" />
      {#if d.season}
        <BudgetBlock label={t('dashboard.seasonBudget', { name: d.season.season.name })} line={d.season.money} testid="season-budget" />
      {:else}
        <div><h3 class="text-base font-semibold">{t('dashboard.noSeason')}</h3><p class="text-sm text-muted">{t('dashboard.noSeasonHint')} <a href="/seasons">{t('nav.seasons')}</a></p></div>
      {/if}
    </section>

    <QuickAddGift />

    <section aria-labelledby="tasks-h">
      <h2 id="tasks-h" class="mb-3 text-xl font-semibold">{t('dashboard.todo')}</h2>
      <div class="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
        <GiftRefList title={t('dashboard.toBuy')} refs={d.to_buy} empty={t('dashboard.toBuyEmpty')} testid="list-to-buy" />
        <GiftRefList title={t('dashboard.pendingOrders')} refs={d.pending_orders} empty={t('dashboard.pendingEmpty')} testid="list-pending" showDelivery />
        <GiftRefList title={t('dashboard.overdue')} refs={d.overdue} empty={t('dashboard.overdueEmpty')} testid="list-overdue" showDelivery />
        <GiftRefList title={t('dashboard.toWrap')} refs={d.to_wrap} empty={t('dashboard.toWrapEmpty')} testid="list-to-wrap" />
        <GiftRefList title={t('dashboard.readyToGive')} refs={d.ready_to_give} empty={t('dashboard.readyEmpty')} testid="list-ready" />
        <section class="card card-pad" aria-labelledby="pwg-h" data-testid="list-without-gift">
          <h3 id="pwg-h" class="mb-2 flex items-center justify-between text-base font-semibold">{t('dashboard.peopleWithoutGift')}<span class="badge">{d.people_without_gift.length}</span></h3>
          {#if d.people_without_gift.length === 0}
            <p class="text-sm text-muted">{t('dashboard.peopleWithoutGiftEmpty')}</p>
          {:else}
            <ul class="m-0 list-none space-y-1 p-0">
              {#each d.people_without_gift.slice(0, 8) as p (p.event_id + p.person_id)}
                <li class="flex items-center justify-between gap-2 text-sm">
                  <span><a href="/people/{p.person_id}" class="font-medium">{personName(p.person_id)}</a><span class="text-muted">{' · '}{eventName(p.event_id)}</span></span>
                  <a href="/gifts/new?person_id={p.person_id}&event_id={p.event_id}" class="btn btn-sm" data-testid="add-for-person">{t('common.add')}</a>
                </li>
              {/each}
            </ul>
          {/if}
        </section>
      </div>
    </section>

    {#if !d.season}
      <p class="text-sm text-muted"><CalendarDays size={14} class="mr-1 inline" aria-hidden="true" /><a href="/seasons">{t('dashboard.seasonOverviewLink')}</a></p>
    {/if}
  </div>
{/if}
