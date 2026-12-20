<script lang="ts">
  import { ArrowLeft, Printer } from '@lucide/svelte';
  import { formatDate, today } from '../lib/dates';
  import { applyFilters, parseFilters } from '../lib/filters';
  import { giftTotal, sumGiftMoney } from '../lib/finance';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { paymentLabel, statusLabel } from '../lib/labels';
  import { formatMoney } from '../lib/money';
  import { route } from '../lib/router.svelte';
  import { personName, view } from '../lib/view.svelte';

  const rows = $derived(applyFilters(view.gifts, parseFilters(route.query), view.filterContext));
  const total = $derived(sumGiftMoney(rows));
  const f = (v: number) => formatMoney(v, intlLocale());
</script>

<div class="print-page mx-auto max-w-5xl p-4">
  <div class="no-print mb-4 flex flex-wrap gap-2">
    <a href="/gifts" class="btn"><ArrowLeft size={16} aria-hidden="true" />{t('print.back')}</a>
    <button type="button" class="btn btn-primary" onclick={() => window.print()} data-testid="print-now"><Printer size={16} aria-hidden="true" />{t('print.print')}</button>
    <p class="self-center text-sm text-muted">{t('print.pdfHint')}</p>
  </div>
  <h1 class="mb-1 text-2xl font-semibold">{t('print.giftsTitle')}</h1>
  <p class="mb-3 text-sm text-muted">{formatDate(today(), intlLocale())} · {t('gifts.count', { n: rows.length })}</p>
  <table class="table" data-testid="print-gifts-table">
    <caption class="sr-only">{t('print.giftsTitle')}</caption>
    <thead>
      <tr>
        <th scope="col">{t('field.title')}</th>
        <th scope="col">{t('gift.recipients')}</th>
        <th scope="col">{t('field.event_id')}</th>
        <th scope="col">{t('field.status')}</th>
        <th scope="col">{t('field.payment_status')}</th>
        <th scope="col" class="num">{t('gift.total')}</th>
      </tr>
    </thead>
    <tbody>
      {#each rows as g (g.id)}
        <tr>
          <th scope="row" class="!text-ink !font-medium !whitespace-normal">{g.title}</th>
          <td>{g.recipients.map((r) => personName(r.person_id)).join(', ') || '–'}</td>
          <td>{g.event_id ? (view.events.find((e) => e.id === g.event_id)?.name ?? '…') : '–'}</td>
          <td>{statusLabel(g.status)}</td>
          <td>{paymentLabel(g.payment_status)}</td>
          <td class="num">{f(giftTotal(g))}</td>
        </tr>
      {/each}
    </tbody>
    <tfoot>
      <tr><th scope="row" colspan="5">{t('finance.expected')}</th><td class="num font-bold">{f(total.expected)}</td></tr>
    </tfoot>
  </table>
</div>
