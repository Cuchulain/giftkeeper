<script lang="ts">
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { formatDate } from '../lib/dates';
  import { formatMoney } from '../lib/money';
  import type { GiftRef } from '../lib/types';
  import { personName } from '../lib/view.svelte';

  interface Props {
    title: string;
    refs: GiftRef[];
    empty: string;
    testid: string;
    showDelivery?: boolean;
  }
  let { title, refs, empty, testid, showDelivery = false }: Props = $props();
</script>

<section class="card card-pad" aria-labelledby="{testid}-h" data-testid={testid}>
  <h3 id="{testid}-h" class="mb-2 flex items-center justify-between text-base font-semibold">
    {title}<span class="badge" aria-label={t('dashboard.count', { n: refs.length })}>{refs.length}</span>
  </h3>
  {#if refs.length === 0}
    <p class="text-sm text-muted">{empty}</p>
  {:else}
    <ul class="m-0 list-none space-y-1 p-0">
      {#each refs.slice(0, 8) as g (g.id)}
        <li class="flex items-baseline justify-between gap-3 text-sm">
          <span class="min-w-0">
            <a href="/gifts/{g.id}" class="font-medium">{g.title}</a>
            {#if g.recipient_ids.length}<span class="text-muted">{' → '}{g.recipient_ids.map((id) => personName(id)).join(', ')}</span>{/if}
            {#if showDelivery && g.expected_delivery_at}<span class="block text-xs text-danger">{t('dashboard.expected', { date: formatDate(g.expected_delivery_at, intlLocale()) })}</span>{/if}
          </span>
          <span class="num shrink-0 text-muted">{formatMoney(g.total, intlLocale())}</span>
        </li>
      {/each}
    </ul>
    {#if refs.length > 8}<p class="mt-2 text-xs text-muted">{t('dashboard.more', { n: refs.length - 8 })}</p>{/if}
  {/if}
</section>
