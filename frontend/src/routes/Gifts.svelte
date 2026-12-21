<script lang="ts">
  import { ArrowDownAZ, ArrowUpAZ, Download, Filter, Pencil, Plus, Printer, RotateCcw, Search } from '@lucide/svelte';
  import { download, saveBlob } from '../lib/api';
  import { isPending } from '../lib/data.svelte';
  import { currentYear } from '../lib/dates';
  import { activeFilterCount, applyFilters, DEFAULT_FILTERS, filtersToParams, parseFilters, SORT_KEYS, type GiftFilters } from '../lib/filters';
  import { giftTotal } from '../lib/finance';
  import { intlLocale, t, tn } from '../lib/i18n/index.svelte';
  import { paymentLabel, priorityLabel, statusLabel } from '../lib/labels';
  import { formatMoney } from '../lib/money';
  import { buildQuery, navigate, route, router, setQuery } from '../lib/router.svelte';
  import { toast } from '../lib/toast.svelte';
  import { md } from '../lib/viewport.svelte';
  import { GIFT_STATUSES, PRIORITIES, type Gift } from '../lib/types';
  import { groupLabel, knownYears, personName, view } from '../lib/view.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import GiftDetail from '../components/GiftDetail.svelte';
  import MoneyInput from '../components/MoneyInput.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import SplitView from '../components/SplitView.svelte';
  import StatusMenu from '../components/StatusMenu.svelte';

  let { giftId }: { giftId?: string } = $props();

  const filters = $derived(parseFilters(route.query));
  const rows = $derived(applyFilters(view.gifts, filters, view.filterContext));
  const filterCount = $derived(activeFilterCount(filters));
  const years = $derived(knownYears(currentYear()));
  let showFilters = $state(false);
  let exporting = $state(false);

  function update(patch: Partial<GiftFilters>) {
    setQuery(filtersToParams({ ...filters, ...patch }));
  }

  function toggle<T>(list: T[], v: T): T[] {
    return list.includes(v) ? list.filter((x) => x !== v) : [...list, v];
  }

  function reset() {
    setQuery(filtersToParams({ ...DEFAULT_FILTERS, sort: filters.sort, order: filters.order }));
  }

  function recipientsLabel(g: Gift): string {
    const names = g.recipients.map((r) => personName(r.person_id));
    if (names.length <= 2) return names.join(', ');
    return `${names.slice(0, 2).join(', ')} +${names.length - 2}`;
  }

  /** Edit link that returns to this list with the current filters after saving. */
  const editHref = (id: string) => `/gifts/${id}/edit?return=${encodeURIComponent('/gifts' + router.search)}`;

  function open(id: string) {
    navigate(`/gifts/${id}${location.search}`);
  }

  function rowClick(e: MouseEvent, id: string) {
    if ((e.target as HTMLElement).closest('a, button, input, select, [popover]')) return;
    open(id);
  }

  function closeDetail() {
    navigate(`/gifts${location.search}`);
  }

  const queryString = $derived(buildQuery(filtersToParams(filters)));

  async function exportCsv() {
    exporting = true;
    try {
      const { blob, filename } = await download(`/export/gifts.csv${queryString}`);
      saveBlob(blob, filename ?? 'giftkeeper-gifts.csv');
    } catch (e) {
      toast(e instanceof Error ? e.message : String(e), 'error');
    } finally {
      exporting = false;
    }
  }

  const quick = [
    { key: 'unpaid', label: 'filter.unpaid' },
    { key: 'unwrapped', label: 'filter.unwrapped' },
    { key: 'undelivered', label: 'filter.undelivered' },
    { key: 'ideas', label: 'filter.ideas' }
  ] as const;
</script>

<PageHeader title={t('nav.gifts')} subtitle={tn('gifts.count', rows.length)}>
  {#snippet actions()}
    <a href="/gifts/new" class="btn btn-primary" data-testid="gift-new"><Plus size={18} aria-hidden="true" />{t('gift.new')}</a>
    <a href="/print/gifts{queryString}" class="btn" data-testid="gifts-print"><Printer size={17} aria-hidden="true" /><span class="hidden sm:inline">{t('common.print')}</span></a>
    <button type="button" class="btn" disabled={exporting} onclick={exportCsv} data-testid="gifts-export-csv"><Download size={17} aria-hidden="true" /><span class="hidden sm:inline">CSV</span></button>
  {/snippet}
</PageHeader>

<SplitView hasDetail={!!giftId}>
  {#snippet list()}
    <section aria-label={t('gifts.filters')} class="mb-4 space-y-3">
      <div class="flex flex-wrap items-center gap-2">
        <div class="relative min-w-52 flex-1">
          <Search size={17} class="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-muted" aria-hidden="true" />
          <input
            type="search"
            class="input pl-9"
            placeholder={t('gifts.searchPlaceholder')}
            aria-label={t('common.search')}
            value={filters.q}
            oninput={(e) => update({ q: e.currentTarget.value })}
            data-testid="gift-search"
          />
        </div>
        <button type="button" class="btn" aria-expanded={showFilters} aria-controls="gift-filters" onclick={() => (showFilters = !showFilters)} data-testid="filters-toggle">
          <Filter size={17} aria-hidden="true" />{t('gifts.filters')}{#if filterCount > 0}<span class="badge badge-green">{filterCount}</span>{/if}
        </button>
        <label class="sr-only" for="gift-sort">{t('gifts.sort')}</label>
        <select id="gift-sort" class="select !w-auto" value={filters.sort} onchange={(e) => update({ sort: e.currentTarget.value as GiftFilters['sort'] })} data-testid="gift-sort">
          {#each SORT_KEYS as k (k)}<option value={k}>{t(`sort.${k}`)}</option>{/each}
        </select>
        <button
          type="button"
          class="btn btn-icon"
          aria-label={filters.order === 'asc' ? t('gifts.orderAsc') : t('gifts.orderDesc')}
          onclick={() => update({ order: filters.order === 'asc' ? 'desc' : 'asc' })}
          data-testid="gift-order"
        >
          {#if filters.order === 'asc'}<ArrowUpAZ size={18} aria-hidden="true" />{:else}<ArrowDownAZ size={18} aria-hidden="true" />{/if}
        </button>
      </div>

      <div class="flex flex-wrap gap-2" role="group" aria-label={t('gifts.quickFilters')}>
        {#each quick as q (q.key)}
          <button type="button" class="chip" aria-pressed={filters[q.key]} data-testid="quick-{q.key}" onclick={() => update({ [q.key]: !filters[q.key] })}>{t(q.label)}</button>
        {/each}
      </div>

      {#if showFilters}
        <div id="gift-filters" class="card card-pad grid gap-4 sm:grid-cols-2 xl:grid-cols-3" data-testid="gift-filters">
          <div>
            <label class="label" for="f-year">{t('filter.year')}</label>
            <select id="f-year" class="select" value={filters.year ?? ''} onchange={(e) => update({ year: e.currentTarget.value ? Number(e.currentTarget.value) : null })}>
              <option value="">{t('filter.all')}</option>
              {#each years as y (y)}<option value={y}>{y}</option>{/each}
            </select>
          </div>
          <div>
            <label class="label" for="f-season">{t('filter.season')}</label>
            <select id="f-season" class="select" value={filters.season_id ?? ''} onchange={(e) => update({ season_id: e.currentTarget.value || null })}>
              <option value="">{t('filter.all')}</option>
              {#each view.seasons as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
            </select>
          </div>
          <div>
            <label class="label" for="f-event">{t('filter.event')}</label>
            <select id="f-event" class="select" value={filters.event_id ?? ''} onchange={(e) => update({ event_id: e.currentTarget.value || null })} data-testid="filter-event">
              <option value="">{t('filter.all')}</option>
              <option value="none">{t('gift.noEvent')}</option>
              {#each view.events as ev (ev.id)}<option value={ev.id}>{ev.name} ({ev.year})</option>{/each}
            </select>
          </div>
          <div>
            <label class="label" for="f-person">{t('filter.person')}</label>
            <select id="f-person" class="select" value={filters.person_id ?? ''} onchange={(e) => update({ person_id: e.currentTarget.value || null })} data-testid="filter-person">
              <option value="">{t('filter.all')}</option>
              {#each view.people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
            </select>
          </div>
          <div>
            <label class="label" for="f-group">{t('filter.group')}</label>
            <select id="f-group" class="select" value={filters.group_id ?? ''} onchange={(e) => update({ group_id: e.currentTarget.value || null })}>
              <option value="">{t('filter.all')}</option>
              {#each view.groups as g (g.id)}<option value={g.id}>{groupLabel(g)}</option>{/each}
            </select>
          </div>
          <div class="grid grid-cols-2 gap-2">
            <div>
              <label class="label" for="f-min">{t('filter.minPrice')}</label>
              <MoneyInput id="f-min" value={filters.min_price} onchange={(v) => update({ min_price: v })} />
            </div>
            <div>
              <label class="label" for="f-max">{t('filter.maxPrice')}</label>
              <MoneyInput id="f-max" value={filters.max_price} onchange={(v) => update({ max_price: v })} />
            </div>
          </div>
          <fieldset class="sm:col-span-2 xl:col-span-3">
            <legend class="label">{t('field.status')}</legend>
            <div class="flex flex-wrap gap-2">
              {#each GIFT_STATUSES as s (s)}
                <button type="button" class="chip" aria-pressed={filters.status.includes(s)} data-testid="filter-status-{s}" onclick={() => update({ status: toggle(filters.status, s) })}>{statusLabel(s)}</button>
              {/each}
            </div>
          </fieldset>
          <fieldset class="sm:col-span-2 xl:col-span-3">
            <legend class="label">{t('field.priority')}</legend>
            <div class="flex flex-wrap gap-2">
              {#each PRIORITIES as p (p)}
                <button type="button" class="chip" aria-pressed={filters.priority.includes(p)} onclick={() => update({ priority: toggle(filters.priority, p) })}>{priorityLabel(p)}</button>
              {/each}
            </div>
          </fieldset>
          <div class="sm:col-span-2 xl:col-span-3">
            <button type="button" class="btn btn-sm" onclick={reset} data-testid="filters-reset"><RotateCcw size={15} aria-hidden="true" />{t('filter.reset')}</button>
          </div>
        </div>
      {/if}
    </section>

    {#if rows.length === 0}
      <EmptyState title={view.gifts.length === 0 ? t('gifts.empty') : t('gifts.noMatch')} text={view.gifts.length === 0 ? t('gifts.emptyHint') : undefined}>
        {#if view.gifts.length === 0}
          <a href="/gifts/new" class="btn btn-primary"><Plus size={18} aria-hidden="true" />{t('gift.new')}</a>
        {:else}
          <button type="button" class="btn" onclick={reset}>{t('filter.reset')}</button>
        {/if}
      </EmptyState>
    {:else}
      {#if md.current}
      <!-- Desktop / tablet table -->
      <div class="card overflow-x-auto">
        <table class="table" data-testid="gift-table">
          <caption class="sr-only">{t('nav.gifts')}</caption>
          <thead>
            <tr>
              <th scope="col">{t('field.title')}</th>
              <th scope="col">{t('gift.recipients')}</th>
              <th scope="col" class="hidden xl:table-cell">{t('field.event_id')}</th>
              <th scope="col">{t('field.status')}</th>
              <th scope="col" class="num">{t('gift.total')}</th>
              <th scope="col" class="hidden xl:table-cell">{t('field.payment_status')}</th>
              <th scope="col" class="w-px"><span class="sr-only">{t('common.actions')}</span></th>
            </tr>
          </thead>
          <tbody>
            {#each rows as g (g.id)}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
              <tr aria-selected={g.id === giftId} data-testid="gift-row" data-gift-id={g.id} onclick={(e) => rowClick(e, g.id)} class="cursor-pointer">
                <th scope="row" class="!text-ink !font-medium !whitespace-normal">
                  <a href="/gifts/{g.id}{router.search}" class="font-medium" data-testid="gift-link">{g.title}</a>
                  {#if isPending('gift', g.id)}<span class="badge badge-gold ml-1" title={t('sync.waiting')}>•</span>{/if}
                  {#if g.priority === 'high'}<span class="badge badge-gold ml-1">{priorityLabel('high')}</span>{/if}
                </th>
                <td>{recipientsLabel(g) || '–'}</td>
                <td class="hidden xl:table-cell">{g.event_id ? (view.events.find((e) => e.id === g.event_id)?.name ?? '…') : '–'}</td>
                <td><StatusMenu gift={g} /></td>
                <td class="num">{formatMoney(giftTotal(g), intlLocale())}</td>
                <td class="hidden xl:table-cell">{paymentLabel(g.payment_status)}</td>
                <td class="w-px">
                  <a href={editHref(g.id)} class="btn btn-sm btn-icon" title={t('common.edit')} aria-label="{t('common.edit')}: {g.title}" data-testid="gift-row-edit"><Pencil size={15} aria-hidden="true" /></a>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>

      {:else}
      <!-- Mobile cards -->
      <ul class="m-0 list-none space-y-2 p-0" data-testid="gift-cards">
        {#each rows as g (g.id)}
          <li class="card card-pad" data-testid="gift-card" data-gift-id={g.id}>
            <div class="flex items-start justify-between gap-2">
              <a href="/gifts/{g.id}" class="min-w-0 text-base font-semibold break-words">{g.title}</a>
              <span class="num font-semibold">{formatMoney(giftTotal(g), intlLocale())}</span>
            </div>
            <p class="mt-0.5 text-sm text-muted">{recipientsLabel(g) || t('gift.noRecipients')}{#if g.event_id}{' · '}{view.events.find((e) => e.id === g.event_id)?.name ?? '…'}{/if}</p>
            <div class="mt-2 flex flex-wrap items-center gap-2">
              <StatusMenu gift={g} />
              <span class="badge">{paymentLabel(g.payment_status)}</span>
              {#if isPending('gift', g.id)}<span class="badge badge-gold">{t('sync.waiting')}</span>{/if}
              <a href={editHref(g.id)} class="btn btn-sm ml-auto" aria-label="{t('common.edit')}: {g.title}" data-testid="gift-card-edit"><Pencil size={15} aria-hidden="true" />{t('common.edit')}</a>
            </div>
          </li>
        {/each}
      </ul>
      {/if}
    {/if}
  {/snippet}
  {#snippet detail()}
    {#if giftId}<GiftDetail {giftId} onclose={closeDetail} />{/if}
  {/snippet}
</SplitView>
