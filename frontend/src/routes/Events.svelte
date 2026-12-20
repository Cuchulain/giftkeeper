<script lang="ts">
  import { Plus } from '@lucide/svelte';
  import { currentYear, daysUntil, formatDate } from '../lib/dates';
  import { sumGiftMoney, isGone, READY_STATUSES } from '../lib/finance';
  import { intlLocale, t, tn } from '../lib/i18n/index.svelte';
  import { countdownLabel, eventStatusLabel } from '../lib/labels';
  import { formatMoney } from '../lib/money';
  import { buildQuery, navigate, route, setQuery } from '../lib/router.svelte';
  import type { EventStatus, GiftEvent } from '../lib/types';
  import { knownYears, view } from '../lib/view.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import EventDetail from '../components/EventDetail.svelte';
  import EventForm from '../components/EventForm.svelte';
  import Icon from '../components/Icon.svelte';
  import Modal from '../components/Modal.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import SplitView from '../components/SplitView.svelte';

  let { eventId }: { eventId?: string } = $props();

  const STATUSES: EventStatus[] = ['active', 'completed', 'archived'];
  const q = $derived(route.query);
  const yearFilter = $derived(q.get('year') ? Number(q.get('year')) : null);
  const statusFilter = $derived<EventStatus[]>(
    q.has('status') ? (q.get('status') ?? '').split(',').filter((s): s is EventStatus => (STATUSES as string[]).includes(s)) : ['active', 'completed']
  );
  const years = $derived(knownYears(currentYear()));

  const filtered = $derived(
    view.events.filter((e) => (yearFilter === null || e.year === yearFilter) && statusFilter.includes(e.status))
  );
  const byYear = $derived.by(() => {
    const m = new Map<number, GiftEvent[]>();
    for (const e of filtered) {
      const l = m.get(e.year);
      if (l) l.push(e);
      else m.set(e.year, [e]);
    }
    return [...m.entries()].sort((a, b) => b[0] - a[0]);
  });

  let creating = $state(false);

  function setFilter(next: { year?: number | null; status?: EventStatus[] }) {
    const year = next.year === undefined ? yearFilter : next.year;
    const status = next.status ?? statusFilter;
    setQuery({ year, status: status.join(',') === 'active,completed' ? null : status.join(',') });
  }

  function toggleStatus(s: EventStatus) {
    setFilter({ status: statusFilter.includes(s) ? statusFilter.filter((x) => x !== s) : [...statusFilter, s] });
  }

  function stats(e: GiftEvent) {
    const gifts = view.giftsByEvent.get(e.id) ?? [];
    const live = gifts.filter((g) => !isGone(g.status));
    return {
      total: live.length,
      ready: live.filter((g) => READY_STATUSES.includes(g.status)).length,
      money: sumGiftMoney(gifts),
      recipients: (view.recipientsByEvent.get(e.id) ?? []).length
    };
  }
</script>

<PageHeader title={t('nav.events')}>
  {#snippet actions()}
    <button type="button" class="btn btn-primary" onclick={() => (creating = true)} data-testid="event-new"><Plus size={18} aria-hidden="true" />{t('events.new')}</button>
  {/snippet}
</PageHeader>

<nav class="mb-4 flex gap-2" aria-label={t('events.tabs')}>
  <a href="/events" class="chip active" aria-current="page" data-testid="tab-events">{t('nav.events')}</a>
  <a href="/seasons" class="chip" data-testid="tab-seasons">{t('nav.seasons')}</a>
</nav>

<SplitView hasDetail={!!eventId}>
  {#snippet list()}
    <div class="mb-4 flex flex-wrap items-center gap-2">
      <label class="sr-only" for="ev-year">{t('filter.year')}</label>
      <select id="ev-year" class="select !w-auto" value={yearFilter ?? ''} onchange={(e) => setFilter({ year: e.currentTarget.value ? Number(e.currentTarget.value) : null })} data-testid="events-year">
        <option value="">{t('filter.allYears')}</option>
        {#each years as y (y)}<option value={y}>{y}</option>{/each}
      </select>
      <div class="flex flex-wrap gap-2" role="group" aria-label={t('events.statusFilter')}>
        {#each STATUSES as s (s)}
          <button type="button" class="chip" aria-pressed={statusFilter.includes(s)} data-testid="events-status-{s}" onclick={() => toggleStatus(s)}>{eventStatusLabel(s)}</button>
        {/each}
      </div>
    </div>

    {#if byYear.length === 0}
      <EmptyState title={view.events.length === 0 ? t('events.empty') : t('events.noMatch')} text={view.events.length === 0 ? t('events.emptyHint') : undefined}>
        {#if view.events.length === 0}<button type="button" class="btn btn-primary" onclick={() => (creating = true)}>{t('events.new')}</button>{/if}
      </EmptyState>
    {:else}
      <div class="space-y-6" data-testid="events-list">
        {#each byYear as [year, list] (year)}
          <section aria-labelledby="y-{year}">
            <h2 id="y-{year}" class="mb-2 text-lg font-semibold">{year}</h2>
            <ul class="m-0 grid list-none gap-3 p-0 {eventId ? '' : 'md:grid-cols-2 xl:grid-cols-3'}">
              {#each list as e (e.id)}
                {@const s = stats(e)}
                {@const days = daysUntil(e.date)}
                <li class="card card-pad flex gap-3 {e.id === eventId ? 'ring-2 ring-primary' : ''}" data-testid="event-card" data-event-id={e.id}>
                  <span class="flex size-10 shrink-0 items-center justify-center rounded-xl text-white" style="background:{e.color}" aria-hidden="true"><Icon name={e.icon} size={20} /></span>
                  <div class="min-w-0 flex-1">
                    <h3 class="truncate text-base font-semibold"><a href="/events/{e.id}" class="text-ink no-underline hover:underline" data-testid="event-link">{e.name}</a></h3>
                    <p class="text-sm text-muted">{formatDate(e.date, intlLocale())}{#if e.status === 'active'}{' · '}{countdownLabel(days)}{/if}</p>
                    <p class="mt-1 text-sm">{t('events.cardStats', { ready: s.ready, total: s.total, people: tn('events.peopleCount', s.recipients) })}</p>
                    <p class="text-sm text-muted">{formatMoney(s.money.expected, intlLocale())}{#if e.budget !== null} / {formatMoney(e.budget, intlLocale())}{/if}</p>
                    {#if e.status !== 'active'}<span class="badge mt-1">{eventStatusLabel(e.status)}</span>{/if}
                  </div>
                </li>
              {/each}
            </ul>
          </section>
        {/each}
      </div>
    {/if}
  {/snippet}
  {#snippet detail()}
    {#if eventId}<EventDetail {eventId} onclose={() => navigate('/events' + buildQuery({ year: yearFilter }))} />{/if}
  {/snippet}
</SplitView>

<Modal bind:open={creating} title={t('events.new')} testid="event-create-dialog" wide>
  {#if creating}<EventForm onclose={() => (creating = false)} initialYear={yearFilter ?? currentYear()} />{/if}
</Modal>
