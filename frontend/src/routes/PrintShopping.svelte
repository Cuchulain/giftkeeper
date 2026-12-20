<script lang="ts">
  import { ArrowLeft, Printer } from '@lucide/svelte';
  import { formatDate, today } from '../lib/dates';
  import { giftTotal } from '../lib/finance';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { formatMoney } from '../lib/money';
  import { personName, view } from '../lib/view.svelte';
  import type { Gift } from '../lib/types';

  // Shopping list: ideas and selected gifts in events that are not archived (or without an event).
  const toBuy = $derived(
    view.gifts.filter((g) => {
      if (g.status !== 'idea' && g.status !== 'selected') return false;
      const ev = g.event_id ? view.events.find((e) => e.id === g.event_id) : undefined;
      return !ev || ev.status !== 'archived';
    })
  );
  const groups = $derived.by(() => {
    const m = new Map<string, Gift[]>();
    for (const g of toBuy) {
      const key = g.store?.trim() || '';
      const l = m.get(key);
      if (l) l.push(g);
      else m.set(key, [g]);
    }
    return [...m.entries()].sort((a, b) => (a[0] === '' ? 1 : b[0] === '' ? -1 : a[0].localeCompare(b[0], 'cs')));
  });
  const grand = $derived(toBuy.reduce((s, g) => s + giftTotal(g), 0));
  const f = (v: number) => formatMoney(v, intlLocale());
</script>

<div class="print-page mx-auto max-w-3xl p-4">
  <div class="no-print mb-4 flex flex-wrap gap-2">
    <a href="/gifts" class="btn"><ArrowLeft size={16} aria-hidden="true" />{t('print.back')}</a>
    <button type="button" class="btn btn-primary" onclick={() => window.print()} data-testid="print-now"><Printer size={16} aria-hidden="true" />{t('print.print')}</button>
    <p class="self-center text-sm text-muted">{t('print.pdfHint')}</p>
  </div>
  <h1 class="mb-1 text-2xl font-semibold">{t('print.shoppingTitle')}</h1>
  <p class="mb-4 text-sm text-muted">{formatDate(today(), intlLocale())} · {t('gifts.count', { n: toBuy.length })}</p>

  {#if toBuy.length === 0}
    <p>{t('print.shoppingEmpty')}</p>
  {:else}
    <div class="space-y-5" data-testid="print-shopping">
      {#each groups as [storeName, list] (storeName)}
        <table class="table">
          <caption>{storeName || t('print.noStore')}</caption>
          <thead><tr><th scope="col" class="w-8"><span class="sr-only">{t('print.done')}</span></th><th scope="col">{t('field.title')}</th><th scope="col">{t('gift.recipient')}</th><th scope="col" class="num">{t('gift.total')}</th></tr></thead>
          <tbody>
            {#each list as g (g.id)}
              <tr>
                <td><span class="inline-block size-4 rounded-sm border border-ink" aria-hidden="true"></span></td>
                <th scope="row" class="!text-ink !font-medium !whitespace-normal">{g.title}{#if g.url}<span class="block text-xs font-normal break-all text-muted">{g.url}</span>{/if}</th>
                <td>{g.recipients.map((r) => personName(r.person_id)).join(', ') || '–'}</td>
                <td class="num">{f(giftTotal(g))}</td>
              </tr>
            {/each}
          </tbody>
          <tfoot><tr><th scope="row" colspan="3">{t('print.subtotal')}</th><td class="num font-semibold">{f(list.reduce((s, g) => s + giftTotal(g), 0))}</td></tr></tfoot>
        </table>
      {/each}
      <p class="text-right text-lg font-bold">{t('print.grandTotal')}: {f(grand)}</p>
    </div>
  {/if}
</div>
