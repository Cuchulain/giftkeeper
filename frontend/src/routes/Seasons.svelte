<script lang="ts">
  import { Plus } from '@lucide/svelte';
  import { mutate } from '../lib/data.svelte';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { formatMoney } from '../lib/money';
  import { sumGiftMoney } from '../lib/finance';
  import { toast } from '../lib/toast.svelte';
  import { view } from '../lib/view.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import Modal from '../components/Modal.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import SeasonForm from '../components/SeasonForm.svelte';

  let creating = $state(false);
  const seasons = $derived(view.seasons.filter((s) => !s.archived));

  function stats(seasonId: string) {
    const events = view.events.filter((e) => e.season_id === seasonId);
    const gifts = events.flatMap((e) => view.giftsByEvent.get(e.id) ?? []);
    return { events: events.length, money: sumGiftMoney(gifts) };
  }
</script>

<PageHeader title={t('nav.seasons')}>
  {#snippet actions()}
    <button type="button" class="btn btn-primary" onclick={() => (creating = true)} data-testid="season-new"><Plus size={18} aria-hidden="true" />{t('seasons.new')}</button>
  {/snippet}
</PageHeader>

<nav class="mb-4 flex gap-2" aria-label={t('events.tabs')}>
  <a href="/events" class="chip" data-testid="tab-events">{t('nav.events')}</a>
  <a href="/seasons" class="chip active" aria-current="page" data-testid="tab-seasons">{t('nav.seasons')}</a>
</nav>

{#if seasons.length === 0}
  <EmptyState title={t('seasons.empty')} text={t('seasons.emptyHint')}>
    <button type="button" class="btn btn-primary" onclick={() => (creating = true)}>{t('seasons.new')}</button>
  </EmptyState>
{:else}
  <ul class="m-0 grid list-none gap-3 p-0 md:grid-cols-2 xl:grid-cols-3" data-testid="seasons-list">
    {#each seasons as s (s.id)}
      {@const st = stats(s.id)}
      <li class="card card-pad space-y-2" data-testid="season-card" data-season-id={s.id}>
        <h2 class="text-lg font-semibold"><a href="/seasons/{s.id}" class="text-ink no-underline hover:underline" data-testid="season-link">{s.name}</a></h2>
        <p class="text-sm text-muted">{s.year} · {t('seasons.eventsCount', { n: st.events })}</p>
        <p class="text-sm">{t('finance.expected')}: <strong>{formatMoney(st.money.expected, intlLocale())}</strong>{#if s.budget !== null} / {formatMoney(s.budget, intlLocale())}{/if}</p>
        <div class="flex flex-wrap gap-2 pt-1">
          <a href="/seasons/{s.id}" class="btn btn-sm btn-primary">{t('seasons.overview')}</a>
          <button type="button" class="btn btn-sm" onclick={() => mutate('season', s.id, { archived: true }).then(() => toast(t('seasons.archived'), 'success'))}>{t('common.archive')}</button>
        </div>
      </li>
    {/each}
  </ul>
{/if}

<Modal bind:open={creating} title={t('seasons.new')} testid="season-create-dialog">
  {#if creating}<SeasonForm onclose={() => (creating = false)} />{/if}
</Modal>
