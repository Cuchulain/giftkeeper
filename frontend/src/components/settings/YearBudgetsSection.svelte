<script lang="ts">
  import { Plus, Trash2 } from '@lucide/svelte';
  import { ApiError, del, put } from '../../lib/api';
  import { currentYear } from '../../lib/dates';
  import { t } from '../../lib/i18n/index.svelte';
  import { createModel } from '../../lib/readmodels.svelte';
  import { toast } from '../../lib/toast.svelte';
  import type { YearBudget } from '../../lib/types';
  import MoneyInput from '../MoneyInput.svelte';
  import SettingsSection from './SettingsSection.svelte';

  const model = createModel<YearBudget[]>(() => '/year-budgets');
  const rows = $derived([...(model.data ?? [])].sort((a, b) => b.year - a.year));
  let newYear = $state(currentYear());
  let newBudget = $state<number | null>(null);
  let invalid = $state(false);

  async function save(year: number, budget: number | null) {
    try {
      if (budget === null) await del(`/year-budgets/${year}`);
      else await put(`/year-budgets/${year}`, { budget });
      await model.reload();
      toast(t('settings.saved'), 'success');
    } catch (e) {
      toast(e instanceof ApiError ? e.message : t('common.needsOnline'), 'error');
    }
  }

  async function add(e: SubmitEvent) {
    e.preventDefault();
    if (newBudget === null || invalid) return;
    await save(newYear, newBudget);
    newBudget = null;
  }
</script>

<SettingsSection id="year-budgets" title={t('settings.yearBudgets')} intro={t('settings.yearBudgetsIntro')}>
  {#if rows.length > 0}
    <ul class="m-0 list-none space-y-2 p-0" data-testid="year-budget-list">
      {#each rows as r (r.year)}
        <li class="grid grid-cols-[4rem_1fr_auto] items-center gap-3">
          <span class="font-semibold">{r.year}</span>
          <MoneyInput id="yb-{r.year}" value={r.budget} aria-label={t('settings.yearBudgetFor', { year: r.year })} oncommit={(v) => save(r.year, v === null ? null : v)} testid="year-budget-{r.year}" />
          <button type="button" class="btn btn-ghost btn-icon" aria-label={t('settings.removeYearBudget', { year: r.year })} onclick={() => save(r.year, null)}><Trash2 size={17} aria-hidden="true" /></button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="text-sm text-muted">{model.loading ? t('common.loading') : t('settings.noYearBudgets')}</p>
  {/if}
  <form class="grid max-w-lg grid-cols-[5rem_1fr_auto] items-end gap-3" onsubmit={add}>
    <div><label class="label" for="yb-new-year">{t('events.year')}</label><input id="yb-new-year" class="input" type="number" min="1900" max="2200" bind:value={newYear} data-testid="year-budget-new-year" /></div>
    <div><label class="label" for="yb-new">{t('field.budget')}</label><MoneyInput id="yb-new" bind:value={newBudget} bind:invalid testid="year-budget-new" /></div>
    <button type="submit" class="btn btn-primary" data-testid="year-budget-add"><Plus size={17} aria-hidden="true" />{t('common.add')}</button>
  </form>
</SettingsSection>
