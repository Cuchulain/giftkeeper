<script lang="ts">
  import { Copy, Pencil, Plus, Trash2, X } from '@lucide/svelte';
  import { ApiError, isNetworkError, post } from '../lib/api';
  import { applyServerRecord, create, isPending, mutate, remove, store } from '../lib/data.svelte';
  import { daysUntil, formatDateLong, shiftYear } from '../lib/dates';
  import { budgetLine, giftTotal, personMoney, sumGiftMoney } from '../lib/finance';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { countdownLabel, eventStatusLabel, kindLabel } from '../lib/labels';
  import { formatMoney } from '../lib/money';
  import { navigate } from '../lib/router.svelte';
  import { syncNow } from '../lib/sync.svelte';
  import { toast } from '../lib/toast.svelte';
  import { type GiftEvent, type EventStatus } from '../lib/types';
  import { groupLabel, view } from '../lib/view.svelte';
  import Avatar from './Avatar.svelte';
  import BudgetBlock from './BudgetBlock.svelte';
  import EventForm from './EventForm.svelte';
  import Field from './Field.svelte';
  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import Modal from './Modal.svelte';
  import MoneyInput from './MoneyInput.svelte';
  import StatusMenu from './StatusMenu.svelte';

  let { eventId, onclose }: { eventId: string; onclose: () => void } = $props();

  const ev = $derived(store.event.get(eventId));
  const recipients = $derived(
    (view.recipientsByEvent.get(eventId) ?? [])
      .map((r) => ({ r, person: store.person.get(r.person_id) }))
      .sort((a, b) => (a.person?.name ?? '').localeCompare(b.person?.name ?? '', 'cs'))
  );
  const gifts = $derived(view.giftsByEvent.get(eventId) ?? []);
  const line = $derived(budgetLine(sumGiftMoney(gifts), ev?.budget ?? null));
  const availablePeople = $derived(view.activePeople.filter((p) => !recipients.some((x) => x.r.person_id === p.id)));
  const myPersonId = $derived(view.myPersonId);

  let editing = $state(false);
  let cloning = $state(false);
  let addPerson = $state('');
  let addGroup = $state('');
  let cloneYear = $state(0);
  let cloneDate = $state('');
  let cloneName = $state('');
  let cloneSeason = $state('');
  let cloneBusy = $state(false);

  $effect(() => {
    if (ev && !cloning) {
      cloneYear = ev.year + 1;
      cloneDate = '';
      cloneName = ev.name.replace(String(ev.year), String(ev.year + 1));
      cloneSeason = ev.season_id ?? '';
    }
  });

  const statusItems = $derived(
    (['active', 'completed', 'archived'] as EventStatus[]).map((s) => ({
      id: s,
      label: eventStatusLabel(s),
      checked: ev?.status === s,
      onselect: () => void mutate('event', eventId, { status: s })
    }))
  );

  function giftsFor(personId: string) {
    return gifts.filter((g) => g.recipients.some((r) => r.person_id === personId));
  }

  async function addRecipient(personId: string) {
    if (!personId) return;
    await create('event_recipient', { event_id: eventId, person_id: personId, budget: null });
    addPerson = '';
  }

  async function addWholeGroup() {
    if (!addGroup) return;
    const ids = availablePeople.filter((p) => p.group_id === addGroup).map((p) => p.id);
    for (const id of ids) await create('event_recipient', { event_id: eventId, person_id: id, budget: null });
    addGroup = '';
    toast(t('events.recipientsAdded', { n: ids.length }), 'success');
  }

  async function clone() {
    if (!ev) return;
    cloneBusy = true;
    try {
      const body: Record<string, unknown> = { year: cloneYear };
      if (cloneDate) body.date = cloneDate;
      if (cloneName.trim()) body.name = cloneName.trim();
      if (cloneSeason) body.season_id = cloneSeason;
      const created = await post<GiftEvent>(`/events/${eventId}/clone`, body);
      await applyServerRecord('event', created);
      cloning = false;
      toast(t('events.cloned'), 'success');
      void syncNow();
      navigate(`/events/${created.id}`);
    } catch (e) {
      toast(isNetworkError(e) ? t('common.needsOnline') : e instanceof ApiError ? e.message : String(e), 'error');
    } finally {
      cloneBusy = false;
    }
  }
</script>

{#if !ev}
  <div class="card card-pad"><p>{t('events.notFound')}</p><p class="mt-2"><a href="/events">{t('events.backToList')}</a></p></div>
{:else}
  <article class="card card-pad space-y-5" data-testid="event-detail" data-event-id={ev.id}>
    <header class="space-y-2">
      <div class="flex items-start gap-3">
        <span class="flex size-11 shrink-0 items-center justify-center rounded-xl text-white" style="background:{ev.color}" aria-hidden="true"><Icon name={ev.icon} size={22} /></span>
        <div class="min-w-0 flex-1">
          <h2 class="text-xl font-semibold break-words" data-testid="event-detail-name">{ev.name}</h2>
          <p class="text-sm text-muted">{formatDateLong(ev.date, intlLocale())} · {kindLabel(ev.kind)}</p>
        </div>
        <button type="button" class="btn btn-ghost btn-icon" aria-label={t('common.close')} onclick={onclose}><X size={20} aria-hidden="true" /></button>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <span class="badge" class:badge-gold={daysUntil(ev.date) >= 0 && daysUntil(ev.date) <= 14}>{countdownLabel(daysUntil(ev.date))}</span>
        <Menu items={statusItems} label={t('events.changeStatus')} testid="event-status-menu" itemTestid={(id) => `event-status-${id}`} class="chip" align="start">
          {#snippet trigger()}{eventStatusLabel(ev.status)} ▾{/snippet}
        </Menu>
        {#if isPending('event', ev.id)}<span class="badge badge-gold">{t('sync.waiting')}</span>{/if}
      </div>
      <div class="flex flex-wrap gap-2">
        <button type="button" class="btn btn-sm" onclick={() => (editing = true)} data-testid="event-edit"><Pencil size={15} aria-hidden="true" />{t('common.edit')}</button>
        <button type="button" class="btn btn-sm" onclick={() => (cloning = true)} data-testid="event-clone"><Copy size={15} aria-hidden="true" />{t('events.clone')}</button>
        <a href="/gifts/new?event_id={ev.id}" class="btn btn-sm btn-primary" data-testid="event-add-gift"><Plus size={15} aria-hidden="true" />{t('gift.new')}</a>
        <a href="/gifts?event_id={ev.id}" class="btn btn-sm">{t('events.giftsOf')}</a>
      </div>
    </header>

    <div class="grid gap-3 sm:grid-cols-2">
      <label class="block">
        <span class="label">{t('events.season')}</span>
        <select class="select" value={ev.season_id ?? ''} onchange={(e) => void mutate('event', ev.id, { season_id: e.currentTarget.value || null })} data-testid="event-detail-season">
          <option value="">{t('events.noSeason')}</option>
          {#each view.seasons as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
        </select>
      </label>
      <div>
        <label class="label" for="ed-budget">{t('field.budget')}</label>
        <MoneyInput id="ed-budget" value={ev.budget} oncommit={(v) => mutate('event', ev.id, { budget: v })} testid="event-detail-budget" />
      </div>
    </div>

    <BudgetBlock label={t('events.budgetTitle')} line={line} testid="event-budget-block" />

    {#if ev.notes}<p class="whitespace-pre-line text-sm">{ev.notes}</p>{/if}

    <section aria-labelledby="ed-rec">
      <h3 id="ed-rec" class="mb-2 text-base font-semibold">{t('events.recipients')} ({recipients.length})</h3>
      {#if recipients.length === 0}
        <p class="text-sm text-muted">{t('events.noRecipients')}</p>
      {:else}
        <div class="overflow-x-auto">
          <table class="table" data-testid="event-recipients-table">
            <caption class="sr-only">{t('events.recipients')}</caption>
            <thead>
              <tr>
                <th scope="col">{t('field.person')}</th>
                <th scope="col" class="num">{t('events.personBudget')}</th>
                <th scope="col" class="num">{t('finance.expected')}</th>
                <th scope="col"><span class="sr-only">{t('common.actions')}</span></th>
              </tr>
            </thead>
            <tbody>
              {#each recipients as { r, person } (r.id)}
                {@const own = !!myPersonId && r.person_id === myPersonId}
                {@const pm = personMoney(r.person_id, gifts)}
                {@const over = r.budget !== null && pm.expected > r.budget}
                <tr data-testid="event-recipient-row" data-person-id={r.person_id}>
                  <th scope="row" class="!whitespace-normal">
                    <span class="flex items-center gap-2">
                      {#if person}<Avatar {person} size={28} />{/if}
                      <a href="/people/{r.person_id}" class="!text-ink font-medium">{person?.name ?? '…'}</a>
                    </span>
                    <span class="text-xs font-normal text-muted">{t('events.giftsCount', { n: giftsFor(r.person_id).length })}</span>
                  </th>
                  <td class="min-w-28">
                    {#if own}
                      <span class="text-sm text-muted" title={t('events.ownHidden')}>{t('events.hidden')}</span>
                    {:else}
                      <MoneyInput id="rb-{r.id}" value={r.budget} aria-label={t('events.budgetFor', { name: person?.name ?? '' })} oncommit={(v) => mutate('event_recipient', r.id, { budget: v })} testid="recipient-budget-{r.person_id}" />
                    {/if}
                  </td>
                  <td class="num" class:text-danger={over}>
                    {formatMoney(pm.expected, intlLocale())}{#if over}<span class="block text-xs font-semibold">{t('budget.overShort')}</span>{/if}
                  </td>
                  <td class="num">
                    <button type="button" class="btn btn-ghost btn-sm btn-icon" aria-label={t('events.removeRecipient', { name: person?.name ?? '' })} data-testid="recipient-remove-{r.person_id}" onclick={() => remove('event_recipient', r.id)}>
                      <Trash2 size={16} aria-hidden="true" />
                    </button>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
      <div class="mt-3 grid gap-2 sm:grid-cols-[1fr_auto]">
        <label class="block">
          <span class="sr-only">{t('events.addRecipient')}</span>
          <select class="select" bind:value={addPerson} data-testid="event-add-person-select" onchange={() => addRecipient(addPerson)}>
            <option value="">{t('events.addRecipient')}…</option>
            {#each availablePeople as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
          </select>
        </label>
        <div class="flex gap-2">
          <label class="block min-w-0 flex-1">
            <span class="sr-only">{t('events.addGroup')}</span>
            <select class="select" bind:value={addGroup} data-testid="event-add-group-select">
              <option value="">{t('events.addGroup')}…</option>
              {#each view.groups as g (g.id)}<option value={g.id}>{groupLabel(g)}</option>{/each}
            </select>
          </label>
          <button type="button" class="btn" disabled={!addGroup} onclick={addWholeGroup}>{t('common.add')}</button>
        </div>
      </div>
    </section>

    <section aria-labelledby="ed-gifts">
      <h3 id="ed-gifts" class="mb-2 text-base font-semibold">{t('nav.gifts')} ({gifts.length})</h3>
      {#if gifts.length === 0}
        <p class="text-sm text-muted">{t('events.noGifts')}</p>
      {:else}
        <ul class="m-0 list-none divide-y divide-line p-0">
          {#each gifts as g (g.id)}
            <li class="flex flex-wrap items-center justify-between gap-2 py-2 text-sm">
              <a href="/gifts/{g.id}" class="font-medium">{g.title}</a>
              <span class="flex items-center gap-2"><StatusMenu gift={g} /><span class="num">{formatMoney(giftTotal(g), intlLocale())}</span></span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  </article>

  <Modal bind:open={editing} title={t('events.edit')} testid="event-edit-dialog" wide>
    <EventForm eventId={ev.id} onclose={() => (editing = false)} />
  </Modal>

  <Modal bind:open={cloning} title={t('events.cloneTitle')} testid="event-clone-dialog">
    <form class="space-y-3" onsubmit={(e) => { e.preventDefault(); void clone(); }}>
      <p class="text-sm text-muted">{t('events.cloneHint')}</p>
      <Field label={t('events.year')} id="cl-year"><input id="cl-year" class="input" type="number" min="1900" max="2200" bind:value={cloneYear} required data-testid="clone-year" /></Field>
      <Field label={t('field.name')} id="cl-name"><input id="cl-name" class="input" bind:value={cloneName} data-testid="clone-name" /></Field>
      <Field label={t('field.date')} id="cl-date" hint={ev.kind === 'yule' ? t('events.cloneYuleDateHint') : t('events.cloneDateHint', { date: shiftYear(ev.date, cloneYear) })}>
        <input id="cl-date" class="input" type="date" bind:value={cloneDate} data-testid="clone-date" />
      </Field>
      <Field label={t('events.season')} id="cl-season">
        <select id="cl-season" class="select" bind:value={cloneSeason}>
          <option value="">{t('events.noSeason')}</option>
          {#each view.seasons as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
        </select>
      </Field>
      <div class="flex justify-end gap-2">
        <button type="button" class="btn" onclick={() => (cloning = false)}>{t('common.cancel')}</button>
        <button type="submit" class="btn btn-primary" disabled={cloneBusy} data-testid="clone-submit">{t('events.clone')}</button>
      </div>
    </form>
  </Modal>
{/if}
