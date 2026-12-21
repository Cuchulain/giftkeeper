<script lang="ts">
  import { store } from '../lib/data.svelte';
  import { t } from '../lib/i18n/index.svelte';
  import { back, route, safeReturnPath } from '../lib/router.svelte';
  import type { GiftStatus } from '../lib/types';
  import GiftForm from '../components/GiftForm.svelte';
  import PageHeader from '../components/PageHeader.svelte';

  let { giftId }: { giftId?: string } = $props();

  const exists = $derived(!giftId || store.gift.has(giftId));
  const q = $derived(route.query);
  const initial = $derived({
    title: q.get('title') ?? undefined,
    url: q.get('url') ?? undefined,
    event_id: q.get('event_id') ?? undefined,
    person_id: q.get('person_id') ?? undefined,
    status: (q.get('status') as GiftStatus | null) ?? undefined
  });
  const returnTo = $derived(safeReturnPath(q.get('return')));
</script>

<div class="mx-auto max-w-3xl">
  <PageHeader title={giftId ? t('gift.edit') : t('gift.new')} />
  {#if !exists}
    <div class="card card-pad"><p>{t('gift.notFound')}</p><p class="mt-2"><a href="/gifts">{t('gift.backToList')}</a></p></div>
  {:else}
    <div class="card card-pad">
      {#key giftId ?? 'new'}
        <GiftForm {giftId} {initial} {returnTo} oncancel={() => back(returnTo ?? (giftId ? `/gifts/${giftId}` : '/gifts'))} />
      {/key}
    </div>
  {/if}
</div>
