<script module lang="ts">
  export interface Bar {
    label: string;
    value: number;
    /** Optional second series (e.g. budget next to spending). */
    secondary?: number;
  }
</script>

<script lang="ts">
  import { t, intlLocale } from '../lib/i18n/index.svelte';
  import { money } from '../lib/currency.svelte';
  import { formatMoneyCompact } from '../lib/money';

  interface Props {
    bars: Bar[];
    title: string;
    primaryLabel?: string;
    secondaryLabel?: string;
    /** `money` (haléře) or plain counts. */
    unit?: 'money' | 'count';
    orientation?: 'vertical' | 'horizontal';
    testid?: string;
  }
  let { bars, title, primaryLabel, secondaryLabel, unit = 'money', orientation = 'vertical', testid }: Props = $props();

  const fmt = (v: number) => (unit === 'money' ? money(v) : String(v));
  const fmtShort = (v: number) => (unit === 'money' ? formatMoneyCompact(v, intlLocale()) : String(v));
  const max = $derived(Math.max(1, ...bars.flatMap((b) => [b.value, b.secondary ?? 0])));

  // vertical chart geometry
  const W = 640;
  const H = 240;
  const PAD = { l: 8, r: 8, t: 26, b: 34 };
  const groupW = $derived(bars.length === 0 ? 0 : (W - PAD.l - PAD.r) / bars.length);
  const hasSecondary = $derived(bars.some((b) => b.secondary !== undefined));
  const barW = $derived(Math.min(46, groupW * (hasSecondary ? 0.36 : 0.6)));
  const scale = (v: number) => ((H - PAD.t - PAD.b) * v) / max;
</script>

<figure class="m-0" data-testid={testid}>
  <figcaption class="mb-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-sm">
    <span class="font-serif text-base font-semibold">{title}</span>
    {#if primaryLabel}
      <span class="inline-flex items-center gap-1.5"><span class="inline-block size-3 rounded-sm bg-primary" aria-hidden="true"></span>{primaryLabel}</span>
    {/if}
    {#if hasSecondary && secondaryLabel}
      <span class="inline-flex items-center gap-1.5"><span class="inline-block size-3 rounded-sm bg-gold-bar" aria-hidden="true"></span>{secondaryLabel}</span>
    {/if}
  </figcaption>

  {#if bars.length === 0}
    <p class="text-muted">{t('common.noData')}</p>
  {:else if orientation === 'horizontal'}
    <ul class="m-0 list-none space-y-1.5 p-0">
      {#each bars as b, i (i)}
        <li class="grid grid-cols-[minmax(6rem,10rem)_1fr_auto] items-center gap-2 text-sm">
          <span class="truncate" title={b.label}>{b.label}</span>
          <span class="h-4 rounded-full bg-surface-2" aria-hidden="true">
            <span class="block h-full rounded-full bg-primary" style="width:{Math.max(1, Math.round((b.value / max) * 100))}%"></span>
          </span>
          <span class="num tabular-nums">{fmt(b.value)}</span>
        </li>
      {/each}
    </ul>
  {:else}
    <svg viewBox="0 0 {W} {H}" class="h-auto w-full" role="img" aria-label={title}>
      <line x1={PAD.l} x2={W - PAD.r} y1={H - PAD.b} y2={H - PAD.b} stroke="var(--line)" />
      {#each bars as b, i (i)}
        {@const x0 = PAD.l + i * groupW + (groupW - (hasSecondary ? barW * 2 + 4 : barW)) / 2}
        <rect x={x0} y={H - PAD.b - scale(b.value)} width={barW} height={scale(b.value)} rx="3" fill="var(--primary)" />
        <text x={x0 + barW / 2} y={H - PAD.b - scale(b.value) - 5} text-anchor="middle" font-size="11" fill="var(--text)">{fmtShort(b.value)}</text>
        {#if b.secondary !== undefined}
          <rect x={x0 + barW + 4} y={H - PAD.b - scale(b.secondary)} width={barW} height={scale(b.secondary)} rx="3" fill="var(--gold-bar)" />
          <text x={x0 + barW + 4 + barW / 2} y={H - PAD.b - scale(b.secondary) - 5} text-anchor="middle" font-size="11" fill="var(--text)">{fmtShort(b.secondary)}</text>
        {/if}
        <text x={PAD.l + i * groupW + groupW / 2} y={H - PAD.b + 17} text-anchor="middle" font-size="12" fill="var(--muted)">{b.label}</text>
      {/each}
    </svg>
  {/if}

  {#if bars.length > 0}
    <details class="mt-2 text-sm">
      <summary class="cursor-pointer text-muted">{t('stats.showTable')}</summary>
      <table class="table mt-1">
        <caption class="sr-only">{title}</caption>
        <thead>
          <tr>
            <th scope="col">{t('stats.col.label')}</th>
            <th scope="col" class="num">{primaryLabel ?? t('stats.col.value')}</th>
            {#if hasSecondary}<th scope="col" class="num">{secondaryLabel ?? ''}</th>{/if}
          </tr>
        </thead>
        <tbody>
          {#each bars as b, i (i)}
            <tr>
              <th scope="row">{b.label}</th>
              <td class="num">{fmt(b.value)}</td>
              {#if hasSecondary}<td class="num">{b.secondary === undefined ? '–' : fmt(b.secondary)}</td>{/if}
            </tr>
          {/each}
        </tbody>
      </table>
    </details>
  {/if}
</figure>
