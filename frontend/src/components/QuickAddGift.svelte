<script lang="ts">
  import { Plus } from '@lucide/svelte';
  import { create } from '../lib/data.svelte';
  import { today } from '../lib/dates';
  import { t } from '../lib/i18n/index.svelte';
  import { toast } from '../lib/toast.svelte';
  import { view } from '../lib/view.svelte';
  import MoneyInput from './MoneyInput.svelte';

  let { defaultEventId = '' }: { defaultEventId?: string } = $props();

  let title = $state('');
  let personId = $state('');
  let eventId = $state('');
  let price = $state<number | null>(null);
  let touchedEvent = false;
  let invalid = $state(false);
  let titleInput: HTMLInputElement | undefined = $state();

  const nearest = $derived(defaultEventId || view.events.find((e) => e.status === 'active' && e.date >= today())?.id || '');
  $effect(() => {
    if (!touchedEvent) eventId = nearest;
  });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (title.trim() === '' || invalid) return;
    await create('gift', {
      title: title.trim(),
      event_id: eventId || null,
      estimated_price: price,
      recipients: personId ? [{ person_id: personId, share_amount: null }] : [],
      status: 'idea'
    });
    toast(t('gift.created'), 'success');
    title = '';
    price = null;
    titleInput?.focus();
  }
</script>

<form class="card card-pad space-y-3" onsubmit={submit} aria-labelledby="qa-h" data-testid="quick-add">
  <h2 id="qa-h" class="text-lg font-semibold">{t('quickAdd.title')}</h2>
  <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-[2fr_1.2fr_1.2fr_1fr_auto]">
    <div>
      <label class="label" for="qa-title">{t('field.title')}</label>
      <input id="qa-title" class="input" bind:this={titleInput} bind:value={title} maxlength="200" required data-testid="quick-add-title" />
    </div>
    <div>
      <label class="label" for="qa-person">{t('gift.recipient')}</label>
      <select id="qa-person" class="select" bind:value={personId} data-testid="quick-add-person">
        <option value="">{t('quickAdd.noPerson')}</option>
        {#each view.activePeople as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
      </select>
    </div>
    <div>
      <label class="label" for="qa-event">{t('field.event_id')}</label>
      <select id="qa-event" class="select" bind:value={eventId} onchange={() => (touchedEvent = true)} data-testid="quick-add-event">
        <option value="">{t('gift.noEvent')}</option>
        {#each view.events.filter((e) => e.status === 'active') as ev (ev.id)}<option value={ev.id}>{ev.name} ({ev.year})</option>{/each}
      </select>
    </div>
    <div>
      <label class="label" for="qa-price">{t('field.estimated_price')}</label>
      <MoneyInput id="qa-price" bind:value={price} bind:invalid testid="quick-add-price" />
    </div>
    <div class="flex items-end">
      <button type="submit" class="btn btn-primary w-full" data-testid="quick-add-submit"><Plus size={18} aria-hidden="true" />{t('common.add')}</button>
    </div>
  </div>
</form>
