<script lang="ts">
  import { Check, CircleAlert, Clock, Lock, Minus, Pencil, Plus } from '@lucide/svelte';
  import { isPending, store } from '../lib/data.svelte';
  import { formatDate } from '../lib/dates';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { formatMoney } from '../lib/money';
  import { createModel } from '../lib/readmodels.svelte';
  import { formatDateTime } from '../lib/dates';
  import type { CellState, GiftEvent, OverviewCell, SeasonOverview } from '../lib/types';
  import { md } from '../lib/viewport.svelte';
  import { personName } from '../lib/view.svelte';
  import BudgetBlock from '../components/BudgetBlock.svelte';
  import EventForm from '../components/EventForm.svelte';
  import Icon from '../components/Icon.svelte';
  import Modal from '../components/Modal.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import SeasonForm from '../components/SeasonForm.svelte';

  let { seasonId }: { seasonId: string } = $props();

  // A season created offline does not exist on the server yet; wait for the sync before asking for its overview.
  const model = createModel<SeasonOverview>(() => (isPending('season', seasonId) ? null : `/seasons/${seasonId}/overview`));
  const o = $derived(model.data);
  const season = $derived(store.season.get(seasonId) ?? o?.season);
  let editing = $state(false);
  let addingEvent = $state(false);

  const stateLabel = (s: CellState) => t(`overview.state.${s}`);
  const stateClass: Record<CellState, string> = {
    done: 'cell-done',
    in_progress: 'cell-progress',
    no_gifts: 'cell-none',
    not_assigned: 'cell-na',
    self: 'cell-self'
  };

  function href(personId: string, ev: GiftEvent): string {
    return `/gifts?person_id=${personId}&event_id=${ev.id}`;
  }

  function clickable(c: OverviewCell): boolean {
    return c.assigned || c.total > 0;
  }
</script>

{#snippet cellBody(c: OverviewCell)}
  <span class="flex flex-col items-start gap-0.5">
    <span class="flex items-center gap-1 text-sm font-semibold">
      {#if c.state === 'done'}<Check size={15} aria-hidden="true" />
      {:else if c.state === 'in_progress'}<Clock size={15} aria-hidden="true" />
      {:else if c.state === 'no_gifts'}<CircleAlert size={15} aria-hidden="true" />
      {:else if c.state === 'self'}<Lock size={15} aria-hidden="true" />
      {:else}<Minus size={15} aria-hidden="true" />{/if}
      {stateLabel(c.state)}
    </span>
    {#if c.total > 0}
      <span class="text-xs">{t('overview.cellCount', { ready: c.ready, total: c.total })} · {formatMoney(c.spent, intlLocale())}</span>
    {/if}
    {#if c.budget !== null}<span class="text-xs text-muted">{t('budget.budget')} {formatMoney(c.budget, intlLocale())}</span>{/if}
  </span>
{/snippet}

<PageHeader title={season?.name ?? t('nav.seasons')} subtitle={season ? `${season.year}` : undefined}>
  {#snippet actions()}
    <a href="/seasons" class="btn">{t('nav.seasons')}</a>
    {#if season}
      <button type="button" class="btn" onclick={() => (editing = true)} data-testid="season-edit"><Pencil size={16} aria-hidden="true" />{t('common.edit')}</button>
      <button type="button" class="btn btn-primary" onclick={() => (addingEvent = true)} data-testid="season-add-event"><Plus size={16} aria-hidden="true" />{t('events.new')}</button>
    {/if}
  {/snippet}
</PageHeader>

{#if model.stale && model.at}
  <p class="mb-4 rounded-xl bg-gold-soft px-4 py-2 text-sm text-gold" role="status">{t('common.staleData', { time: formatDateTime(model.at, intlLocale()) })}</p>
{/if}

{#if !o}
  <p class="text-muted" role="status">{model.error ? t('common.loadError') : t('common.loading')}</p>
{:else}
  <div class="space-y-6">
    <section class="card card-pad"><BudgetBlock label={t('overview.seasonTotal')} line={o.season_total} testid="season-total" /></section>

    {#if o.events.length === 0}
      <p class="card card-pad text-muted">{t('overview.noEvents')}</p>
    {:else if o.rows.length === 0}
      <p class="card card-pad text-muted">{t('overview.noPeople')}</p>
    {:else}
      {#if md.current}
      <!-- Desktop matrix -->
      <div class="card overflow-x-auto">
        <table class="table" data-testid="overview-table">
          <caption>{t('overview.caption', { name: o.season.name })}</caption>
          <thead>
            <tr>
              <th scope="col" class="sticky left-0 bg-surface">{t('field.person')}</th>
              {#each o.events as ev (ev.id)}
                <th scope="col" class="!whitespace-normal">
                  <a href="/events/{ev.id}" class="inline-flex items-center gap-1.5 !text-ink"><Icon name={ev.icon} size={14} />{ev.name}</a>
                  <span class="block font-normal">{formatDate(ev.date, intlLocale())}</span>
                </th>
              {/each}
              <th scope="col" class="num">{t('overview.total')}</th>
            </tr>
          </thead>
          <tbody>
            {#each o.rows as row (row.person_id)}
              <tr data-testid="overview-row" data-person-id={row.person_id}>
                <th scope="row" class="sticky left-0 bg-surface !whitespace-normal">
                  <a href="/people/{row.person_id}" class="!text-ink font-medium">{personName(row.person_id)}</a>{#if row.is_self}<span class="badge ml-1">{t('overview.you')}</span>{/if}
                </th>
                {#each o.events as ev (ev.id)}
                  {@const c = row.cells[ev.id]}
                  <td class="border-l border-line p-0 align-top {c ? stateClass[c.state] : 'cell-na'}">
                    {#if c}
                      {#if clickable(c)}
                        <a href={href(row.person_id, ev)} class="block min-h-14 p-3 !text-ink no-underline hover:underline" data-testid="overview-cell-{row.person_id}-{ev.id}" data-state={c.state}>{@render cellBody(c)}</a>
                      {:else}
                        <span class="block min-h-14 p-3" data-testid="overview-cell-{row.person_id}-{ev.id}" data-state={c.state}>{@render cellBody(c)}</span>
                      {/if}
                    {/if}
                  </td>
                {/each}
                <td class="num font-semibold">{formatMoney(row.total, intlLocale())}</td>
              </tr>
            {/each}
          </tbody>
          <tfoot>
            <tr>
              <th scope="row" class="sticky left-0 bg-surface">{t('overview.total')}</th>
              {#each o.events as ev (ev.id)}
                {@const line = o.totals[ev.id]}
                <td class="align-top">
                  {#if line}
                    <span class="font-semibold" class:text-danger={line.over_budget}>{formatMoney(line.expected, intlLocale())}</span>
                    {#if line.budget !== null}<span class="block text-xs text-muted">/ {formatMoney(line.budget, intlLocale())}{#if line.over_budget}{' · '}{t('budget.overShort')}{/if}</span>{/if}
                  {/if}
                </td>
              {/each}
              <td class="num font-bold" data-testid="overview-grand-total">{formatMoney(o.season_total.expected, intlLocale())}</td>
            </tr>
          </tfoot>
        </table>
      </div>

      {:else}
      <!-- Mobile cards -->
      <ul class="m-0 list-none space-y-3 p-0" data-testid="overview-cards">
        {#each o.rows as row (row.person_id)}
          <li class="card card-pad space-y-2" data-person-id={row.person_id}>
            <div class="flex items-center justify-between gap-2">
              <h2 class="text-base font-semibold">{personName(row.person_id)}{#if row.is_self}<span class="badge ml-1">{t('overview.you')}</span>{/if}</h2>
              <span class="num font-semibold">{formatMoney(row.total, intlLocale())}</span>
            </div>
            <ul class="m-0 list-none space-y-1.5 p-0">
              {#each o.events as ev (ev.id)}
                {@const c = row.cells[ev.id]}
                {#if c}
                  <li class="rounded-xl {stateClass[c.state]}">
                    {#if clickable(c)}
                      <a href={href(row.person_id, ev)} class="block min-h-11 p-2.5 !text-ink no-underline" data-testid="overview-card-cell-{row.person_id}-{ev.id}" data-state={c.state}>
                        <span class="block text-xs text-muted">{ev.name}</span>{@render cellBody(c)}
                      </a>
                    {:else}
                      <span class="block min-h-11 p-2.5" data-state={c.state}><span class="block text-xs text-muted">{ev.name}</span>{@render cellBody(c)}</span>
                    {/if}
                  </li>
                {/if}
              {/each}
            </ul>
          </li>
        {/each}
      </ul>
      {/if}
    {/if}

    <section class="card card-pad space-y-4" aria-labelledby="ov-ev">
      <h2 id="ov-ev" class="text-lg font-semibold">{t('overview.eventBudgets')}</h2>
      <div class="grid gap-5 md:grid-cols-2">
        {#each o.events as ev (ev.id)}
          {@const line = o.totals[ev.id]}
          {#if line}<BudgetBlock label={ev.name} {line} testid="overview-event-budget-{ev.id}" />{/if}
        {/each}
      </div>
    </section>
  </div>
{/if}

<Modal bind:open={editing} title={t('seasons.edit')} testid="season-edit-dialog">
  {#if editing}<SeasonForm {seasonId} onclose={() => (editing = false)} />{/if}
</Modal>
<Modal bind:open={addingEvent} title={t('events.new')} testid="event-create-dialog" wide>
  {#if addingEvent}<EventForm initialSeasonId={seasonId} initialYear={season?.year} onclose={() => (addingEvent = false)} />{/if}
</Modal>
