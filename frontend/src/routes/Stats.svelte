<script lang="ts">
  import { currentYear, formatMonthShort, formatDateTime } from '../lib/dates';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { statusLabel } from '../lib/labels';
  import { formatMoney } from '../lib/money';
  import { buildQuery, route, setQuery } from '../lib/router.svelte';
  import { createModel } from '../lib/readmodels.svelte';
  import type { BudgetLine, Budgets, GiftStatus, Stats } from '../lib/types';
  import { eventName, knownYears, personName, view } from '../lib/view.svelte';
  import BarChart from '../components/BarChart.svelte';
  import PageHeader from '../components/PageHeader.svelte';

  const year = $derived(route.query.get('year') ? Number(route.query.get('year')) : currentYear());
  const years = $derived(knownYears(currentYear()));
  const stats = createModel<Stats>(() => `/stats${buildQuery({ year })}`);
  const budgets = createModel<Budgets>(() => `/budgets${buildQuery({ year })}`);
  const s = $derived(stats.data);
  const b = $derived(budgets.data);
  const f = (v: number | null) => formatMoney(v, intlLocale());

  interface BudgetRow {
    key: string;
    label: string;
    level: number;
    line: BudgetLine;
  }
  const budgetRows = $derived.by<BudgetRow[]>(() => {
    if (!b) return [];
    const rows: BudgetRow[] = [{ key: 'year', label: t('stats.yearTotal', { year: b.year.year }), level: 0, line: b.year }];
    for (const se of b.seasons) rows.push({ key: `s-${se.season_id}`, label: view.seasons.find((x) => x.id === se.season_id)?.name ?? '…', level: 1, line: se });
    for (const ev of b.events) {
      rows.push({ key: `e-${ev.event_id}`, label: eventName(ev.event_id), level: 1, line: ev });
      for (const p of ev.people) rows.push({ key: `p-${ev.event_id}-${p.person_id}`, label: personName(p.person_id), level: 2, line: p });
    }
    return rows;
  });
</script>

<PageHeader title={t('nav.stats')}>
  {#snippet actions()}
    <label class="sr-only" for="st-year">{t('filter.year')}</label>
    <select id="st-year" class="select !w-auto" value={year} onchange={(e) => setQuery({ year: e.currentTarget.value })} data-testid="stats-year">
      {#each years as y (y)}<option value={y}>{y}</option>{/each}
    </select>
  {/snippet}
</PageHeader>

{#if stats.stale && stats.at}
  <p class="mb-4 rounded-xl bg-gold-soft px-4 py-2 text-sm text-gold" role="status">{t('common.staleData', { time: formatDateTime(stats.at, intlLocale()) })}</p>
{/if}

{#if !s}
  <p class="text-muted" role="status">{stats.error ? t('common.loadError') : t('common.loading')}</p>
{:else}
  <div class="grid gap-5 lg:grid-cols-2" data-testid="stats">
    <section class="card card-pad lg:col-span-2" aria-label={t('stats.yoy')}>
      <BarChart
        title={t('stats.yoy')}
        primaryLabel={t('finance.expected')}
        secondaryLabel={t('budget.budget')}
        bars={s.years.map((y) => ({ label: String(y.year), value: y.money.expected, ...(y.budget !== null ? { secondary: y.budget } : {}) }))}
        testid="chart-years"
      />
    </section>
    <section class="card card-pad lg:col-span-2" aria-label={t('stats.byMonth', { year })}>
      <BarChart title={t('stats.byMonth', { year })} primaryLabel={t('finance.expected')} bars={s.by_month.map((m) => ({ label: formatMonthShort(m.month, intlLocale()), value: m.money.expected }))} testid="chart-months" />
    </section>
    <section class="card card-pad" aria-label={t('stats.byCategory')}>
      <BarChart
        title={t('stats.byCategory')}
        primaryLabel={t('finance.expected')}
        orientation="horizontal"
        bars={s.by_category.map((c) => ({ label: c.category ?? t('stats.uncategorized'), value: c.money.expected }))}
        testid="chart-categories"
      />
    </section>
    <section class="card card-pad" aria-label={t('stats.byPerson')}>
      <BarChart
        title={t('stats.byPerson')}
        primaryLabel={t('finance.expected')}
        orientation="horizontal"
        bars={s.by_person.map((p) => ({ label: personName(p.person_id), value: p.money.expected }))}
        testid="chart-people"
      />
    </section>
    <section class="card card-pad" aria-label={t('stats.byStatus')}>
      <BarChart
        title={t('stats.byStatus')}
        primaryLabel={t('stats.giftCount')}
        unit="count"
        orientation="horizontal"
        bars={s.by_status.map((x) => ({ label: statusLabel(x.status as GiftStatus), value: x.count }))}
        testid="chart-status"
      />
    </section>
    <section class="card card-pad" aria-label={t('stats.summary')}>
      <h2 class="mb-2 font-serif text-base font-semibold">{t('stats.summary')}</h2>
      {#if b}
        <dl class="grid grid-cols-2 gap-x-4 gap-y-1 text-sm">
          <dt class="text-muted">{t('budget.budget')}</dt><dd class="num">{b.year.budget === null ? t('budget.notSet') : f(b.year.budget)}</dd>
          <dt class="text-muted">{t('finance.planned')}</dt><dd class="num">{f(b.year.planned)}</dd>
          <dt class="text-muted">{t('finance.committed')}</dt><dd class="num">{f(b.year.committed)}</dd>
          <dt class="text-muted">{t('finance.netPaid')}</dt><dd class="num">{f(b.year.net_paid)}</dd>
          <dt class="font-semibold">{t('finance.expected')}</dt><dd class="num font-semibold">{f(b.year.expected)}</dd>
        </dl>
      {/if}
    </section>
  </div>

  {#if b}
    <section class="card mt-5 overflow-x-auto" data-testid="budget-table">
      <table class="table">
        <caption>{t('stats.budgetTable', { year })}</caption>
        <thead>
          <tr>
            <th scope="col">{t('stats.col.label')}</th>
            <th scope="col" class="num">{t('budget.budget')}</th>
            <th scope="col" class="num">{t('finance.expected')}</th>
            <th scope="col" class="num">{t('finance.netPaid')}</th>
            <th scope="col" class="num">{t('budget.remaining')}</th>
            <th scope="col">{t('stats.col.state')}</th>
          </tr>
        </thead>
        <tbody>
          {#each budgetRows as row (row.key)}
            <tr class:font-semibold={row.level === 0}>
              <th scope="row" class="!whitespace-normal {row.level === 0 ? '!text-ink' : '!text-ink !font-normal'}" style="padding-left:{0.75 + row.level * 1.25}rem">{row.label}</th>
              <td class="num">{row.line.budget === null ? '–' : f(row.line.budget)}</td>
              <td class="num">{f(row.line.expected)}</td>
              <td class="num">{f(row.line.net_paid)}</td>
              <td class="num">{row.line.remaining === null ? '–' : f(row.line.remaining)}</td>
              <td>{#if row.line.over_budget}<span class="badge badge-red">{t('budget.overShort')}</span>{:else if row.line.budget !== null}<span class="badge badge-green">{t('budget.ok')}</span>{:else}–{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
{/if}
