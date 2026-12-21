<script lang="ts">
  import { Check, CircleAlert, Clock, Lock, Minus } from '@lucide/svelte';
  import { COVERAGE_SORTS, sortCoverageRows, type CoverageSort } from '../lib/coverage';
  import { formatDate } from '../lib/dates';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { formatMoney } from '../lib/money';
  import type { CellState, GiftEvent, OverviewCell, SeasonOverview } from '../lib/types';
  import { md } from '../lib/viewport.svelte';
  import { personName } from '../lib/view.svelte';
  import Icon from './Icon.svelte';

  interface Props {
    overview: SeasonOverview;
    /** Visible table caption (the season page); the dashboard has its own heading. */
    showCaption?: boolean;
    /** Heading level of the person names in the mobile cards. */
    level?: 2 | 3;
  }
  let { overview: o, showCaption = true, level = 2 }: Props = $props();

  // A UI preference shared by the dashboard and the season page (like locale and theme, not user data).
  const SORT_KEY = 'gk.coverageSort';
  const saved = localStorage.getItem(SORT_KEY) as CoverageSort | null;
  let sort = $state<CoverageSort>(saved && COVERAGE_SORTS.includes(saved) ? saved : 'default');
  const rows = $derived(sortCoverageRows(o.rows, sort));

  function setSort(e: Event) {
    sort = (e.currentTarget as HTMLSelectElement).value as CoverageSort;
    localStorage.setItem(SORT_KEY, sort);
  }

  const stateLabel = (s: CellState) => t(`overview.state.${s}`);
  const stateClass: Record<CellState, string> = {
    done: 'cell-done',
    in_progress: 'cell-progress',
    no_gifts: 'cell-none',
    not_assigned: 'cell-na',
    self: 'cell-self'
  };

  const cellHref = (personId: string, ev: GiftEvent) => `/gifts?person_id=${personId}&event_id=${ev.id}`;
  /** All of the person's gifts in this season. */
  const personHref = (personId: string) => `/gifts?person_id=${personId}&season_id=${o.season.id}`;
  const personLabel = (personId: string) => t('overview.personGifts', { name: personName(personId), season: o.season.name });
  const clickable = (c: OverviewCell) => c.assigned || c.total > 0;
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

{#if o.events.length === 0}
  <p class="card card-pad text-muted">{t('overview.noEvents')}</p>
{:else if o.rows.length === 0}
  <p class="card card-pad text-muted">{t('overview.noPeople')}</p>
{:else}
  <div class="mb-3 flex items-center justify-end gap-2">
    <label for="cov-sort-{o.season.id}" class="text-sm text-muted">{t('overview.sort')}</label>
    <select id="cov-sort-{o.season.id}" class="select w-auto" value={sort} onchange={setSort} data-testid="overview-sort">
      {#each COVERAGE_SORTS as s (s)}<option value={s}>{t(`overview.sort.${s}`)}</option>{/each}
    </select>
  </div>
{#if md.current}
  <!-- Desktop matrix -->
  <div class="card overflow-x-auto">
    <table class="table" data-testid="overview-table">
      <caption class:sr-only={!showCaption}>{t('overview.caption', { name: o.season.name })}</caption>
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
        {#each rows as row (row.person_id)}
          <tr data-testid="overview-row" data-person-id={row.person_id}>
            <th scope="row" class="sticky left-0 bg-surface !whitespace-normal">
              <a href={personHref(row.person_id)} class="!text-ink font-medium" title={personLabel(row.person_id)} data-testid="overview-person-{row.person_id}">{personName(row.person_id)}</a>{#if row.is_self}<span class="badge ml-1">{t('overview.you')}</span>{/if}
            </th>
            {#each o.events as ev (ev.id)}
              {@const c = row.cells[ev.id]}
              <td class="border-l border-line p-0 align-top {c ? stateClass[c.state] : 'cell-na'}">
                {#if c}
                  {#if clickable(c)}
                    <a href={cellHref(row.person_id, ev)} class="block min-h-14 p-3 !text-ink no-underline hover:underline" data-testid="overview-cell-{row.person_id}-{ev.id}" data-state={c.state}>{@render cellBody(c)}</a>
                  {:else}
                    <span class="block min-h-14 p-3" data-testid="overview-cell-{row.person_id}-{ev.id}" data-state={c.state}>{@render cellBody(c)}</span>
                  {/if}
                {/if}
              </td>
            {/each}
            <td class="num font-semibold">
              <a href={personHref(row.person_id)} class="!text-ink no-underline hover:underline" aria-label="{personLabel(row.person_id)}: {formatMoney(row.total, intlLocale())}">{formatMoney(row.total, intlLocale())}</a>
            </td>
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
    {#each rows as row (row.person_id)}
      <li class="card card-pad space-y-2" data-person-id={row.person_id}>
        <a href={personHref(row.person_id)} class="flex min-h-11 items-center justify-between gap-2 !text-ink no-underline" title={personLabel(row.person_id)} data-testid="overview-card-person-{row.person_id}">
          <svelte:element this={`h${level}`} class="text-base font-semibold">{personName(row.person_id)}{#if row.is_self}<span class="badge ml-1">{t('overview.you')}</span>{/if}</svelte:element>
          <span class="num font-semibold">{formatMoney(row.total, intlLocale())}</span>
        </a>
        <ul class="m-0 list-none space-y-1.5 p-0">
          {#each o.events as ev (ev.id)}
            {@const c = row.cells[ev.id]}
            {#if c}
              <li class="rounded-xl {stateClass[c.state]}">
                {#if clickable(c)}
                  <a href={cellHref(row.person_id, ev)} class="block min-h-11 p-2.5 !text-ink no-underline" data-testid="overview-card-cell-{row.person_id}-{ev.id}" data-state={c.state}>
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
