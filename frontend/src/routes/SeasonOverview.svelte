<script lang="ts">
  import { Pencil, Plus } from '@lucide/svelte';
  import { isPending, store } from '../lib/data.svelte';
  import { formatDateTime } from '../lib/dates';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { createModel } from '../lib/readmodels.svelte';
  import type { SeasonOverview } from '../lib/types';
  import BudgetBlock from '../components/BudgetBlock.svelte';
  import EventForm from '../components/EventForm.svelte';
  import Modal from '../components/Modal.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import SeasonCoverage from '../components/SeasonCoverage.svelte';
  import SeasonForm from '../components/SeasonForm.svelte';

  let { seasonId }: { seasonId: string } = $props();

  // A season created offline does not exist on the server yet; wait for the sync before asking for its overview.
  const model = createModel<SeasonOverview>(() => (isPending('season', seasonId) ? null : `/seasons/${seasonId}/overview`));
  const o = $derived(model.data);
  const season = $derived(store.season.get(seasonId) ?? o?.season);
  let editing = $state(false);
  let addingEvent = $state(false);
</script>

<PageHeader title={season?.name ?? t('nav.seasons')} subtitle={season ? `${season.year}` : undefined}>
  {#snippet actions()}
    <a href="/seasons" class="btn">{t('nav.seasons')}</a>
    {#if season}
      <button type="button" class="btn" onclick={() => (editing = true)} data-testid="season-edit"><Pencil size={16} aria-hidden="true" />{t('common.edit')}</button>
      <button type="button" class="btn btn-primary" onclick={() => (addingEvent = true)} data-testid="season-add-event"><Plus size={16} aria-hidden="true" />{t('events.new')}</button>
    {/if}
  {/snippet}
</PageHeader>

{#if model.stale && model.at}
  <p class="mb-4 rounded-xl bg-gold-soft px-4 py-2 text-sm text-gold" role="status">{t('common.staleData', { time: formatDateTime(model.at, intlLocale()) })}</p>
{/if}

{#if !o}
  <p class="text-muted" role="status">{model.error ? t('common.loadError') : t('common.loading')}</p>
{:else}
  <div class="space-y-6">
    <section class="card card-pad"><BudgetBlock label={t('overview.seasonTotal')} line={o.season_total} testid="season-total" /></section>

    <SeasonCoverage overview={o} />

    <section class="card card-pad space-y-4" aria-labelledby="ov-ev">
      <h2 id="ov-ev" class="text-lg font-semibold">{t('overview.eventBudgets')}</h2>
      <div class="grid gap-5 md:grid-cols-2">
        {#each o.events as ev (ev.id)}
          {@const line = o.totals[ev.id]}
          {#if line}<BudgetBlock label={ev.name} {line} testid="overview-event-budget-{ev.id}" />{/if}
        {/each}
      </div>
    </section>
  </div>
{/if}

<Modal bind:open={editing} title={t('seasons.edit')} testid="season-edit-dialog">
  {#if editing}<SeasonForm {seasonId} onclose={() => (editing = false)} />{/if}
</Modal>
<Modal bind:open={addingEvent} title={t('events.new')} testid="event-create-dialog" wide>
  {#if addingEvent}<EventForm initialSeasonId={seasonId} initialYear={season?.year} onclose={() => (addingEvent = false)} />{/if}
</Modal>
