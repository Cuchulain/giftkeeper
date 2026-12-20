<script lang="ts">
  import { TriangleAlert } from '@lucide/svelte';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { formatMoney } from '../lib/money';
  import type { BudgetLine } from '../lib/types';
  import ProgressBar from './ProgressBar.svelte';

  let { label, line, testid }: { label: string; line: BudgetLine; testid?: string } = $props();
  const f = (v: number | null) => formatMoney(v, intlLocale());
</script>

<div class="@container space-y-2" data-testid={testid}>
  <div class="flex flex-wrap items-baseline justify-between gap-2">
    <h3 class="text-base font-semibold">{label}</h3>
    {#if line.over_budget}
      <span class="badge badge-red" role="status"><TriangleAlert size={12} aria-hidden="true" />{t('budget.over', { amount: f(line.expected - (line.budget ?? 0)) })}</span>
    {/if}
  </div>
  {#if line.budget !== null}
    <ProgressBar value={line.expected} max={line.budget} over={line.over_budget} label={label} />
  {/if}
  <dl class="grid grid-cols-2 gap-x-4 gap-y-2 text-sm @md:grid-cols-4">
    <div class="min-w-0"><dt class="truncate text-muted">{t('budget.budget')}</dt><dd class="font-medium tabular-nums">{line.budget === null ? t('budget.notSet') : f(line.budget)}</dd></div>
    <div class="min-w-0"><dt class="truncate text-muted">{t('finance.expected')}</dt><dd class="font-medium tabular-nums">{f(line.expected)}</dd></div>
    <div class="min-w-0"><dt class="truncate text-muted" title={t('finance.netPaidHint')}>{t('finance.netPaid')}</dt><dd class="font-medium tabular-nums">{f(line.net_paid)}</dd></div>
    <div class="min-w-0"><dt class="truncate text-muted">{t('budget.remaining')}</dt><dd class="font-medium tabular-nums" class:text-danger={line.remaining !== null && line.remaining < 0}>{line.remaining === null ? '–' : f(line.remaining)}</dd></div>
  </dl>
</div>
