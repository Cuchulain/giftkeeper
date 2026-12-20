<script lang="ts">
  import { untrack } from 'svelte';
  import { create, mutate, store } from '../lib/data.svelte';
  import { currentYear, isValidDate, nextOccurrence, shiftYear } from '../lib/dates';
  import { t } from '../lib/i18n/index.svelte';
  import { kindLabel } from '../lib/labels';
  import { createModel } from '../lib/readmodels.svelte';
  import { navigate } from '../lib/router.svelte';
  import { toast } from '../lib/toast.svelte';
  import { EVENT_ICONS, EVENT_KINDS, type EventKind, type EventTemplate, type GiftEvent } from '../lib/types';
  import { view } from '../lib/view.svelte';
  import CheckList from './CheckList.svelte';
  import Field from './Field.svelte';
  import Icon from './Icon.svelte';
  import MoneyInput from './MoneyInput.svelte';

  interface Props {
    eventId?: string;
    initialYear?: number;
    initialSeasonId?: string;
    onclose: () => void;
  }
  let { eventId, initialYear = currentYear(), initialSeasonId, onclose }: Props = $props();

  const existing = eventId ? store.event.get(eventId) : undefined;

  let kind = $state<EventKind>(existing?.kind ?? 'yule');
  let name = $state(existing?.name ?? '');
  let date = $state(existing?.date ?? '');
  let icon = $state(existing?.icon ?? 'sun-snow');
  let color = $state(existing?.color ?? '#2f5d50');
  let budget = $state<number | null>(existing?.budget ?? null);
  let seasonId = $state(existing?.season_id ?? initialSeasonId ?? '');
  let personId = $state(existing?.person_id ?? '');
  let recurring = $state(existing?.recurring ?? true);
  let notes = $state(existing?.notes ?? '');
  let recipientIds = $state<string[]>([]);
  let year = $state(existing?.year ?? initialYear);
  let errors = $state<Record<string, string>>({});
  let touchedName = !!existing;
  let touchedDate = !!existing;
  let budgetInvalid = $state(false);
  let busy = $state(false);

  const templates = createModel<EventTemplate[]>(() => (Number.isInteger(year) && year >= 1900 && year <= 2200 ? `/event-templates?year=${year}` : null));

  const FALLBACK: Record<EventKind, { icon: string; color: string; date: string | null; recurring: boolean }> = {
    yule: { icon: 'sun-snow', color: '#b08d3c', date: null, recurring: true },
    christmas: { icon: 'tree-pine', color: '#2f5d50', date: null, recurring: true },
    birthday: { icon: 'cake', color: '#7a2e3a', date: null, recurring: true },
    nameday: { icon: 'flower', color: '#7a2e3a', date: null, recurring: true },
    anniversary: { icon: 'heart', color: '#7a2e3a', date: null, recurring: true },
    custom: { icon: 'gift', color: '#2f5d50', date: null, recurring: false }
  };

  const personForEvent = $derived(personId ? store.person.get(personId) : undefined);

  function templateFor(k: EventKind): { icon: string; color: string; date: string | null; recurring: boolean; name?: string } {
    const tpl = templates.data?.find((x) => x.kind === k);
    if (tpl) return { icon: tpl.icon, color: tpl.color, date: tpl.date, recurring: tpl.recurring, name: tpl.name };
    const fb = FALLBACK[k];
    // Offline fallback: the astronomical Yule date comes from the server; 21 Dec is only a suggestion.
    if (k === 'yule') return { ...fb, date: `${year}-12-21` };
    if (k === 'christmas') return { ...fb, date: `${year}-12-24` };
    return fb;
  }

  function applyKind(k: EventKind) {
    kind = k;
    const tpl = templateFor(k);
    icon = tpl.icon;
    color = tpl.color;
    recurring = tpl.recurring;
    if (!touchedName) name = tpl.name ?? (k === 'custom' ? '' : t(`kind.${k}`));
    if (!touchedDate && tpl.date) date = tpl.date;
    suggestFromPerson();
  }

  function suggestFromPerson() {
    const p = personForEvent;
    if (!p) return;
    if (kind === 'birthday' || kind === 'nameday') {
      if (!touchedName) name = `${t(`kind.${kind}`)} – ${p.name}`;
      const src = kind === 'birthday' ? p.birth_date : p.name_day;
      if (!touchedDate && src) {
        const next = nextOccurrence(src);
        if (next) date = next;
      }
    }
  }

  // Initial template for a new event (and when the template list arrives or the year changes).
  let initialised = !!existing;
  $effect(() => {
    void templates.data;
    untrack(() => {
      if (!initialised || !touchedDate) {
        initialised = true;
        applyKind(kind);
      }
    });
  });

  const personItems = $derived(view.activePeople.map((p) => ({ id: p.id, label: p.name })));

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (busy) return;
    const errs: Record<string, string> = {};
    if (name.trim() === '') errs.name = 'required';
    if (!isValidDate(date)) errs.date = date === '' ? 'required' : 'invalid';
    if (budgetInvalid) errs.budget = 'invalid';
    errors = errs;
    if (Object.keys(errs).length > 0) return;
    busy = true;
    try {
      const fields: Partial<GiftEvent> = {
        name: name.trim(),
        kind,
        date,
        year: Number(date.slice(0, 4)),
        icon,
        color,
        budget,
        notes: notes.trim() === '' ? null : notes.trim(),
        recurring,
        season_id: seasonId || null,
        person_id: personId || null
      };
      if (existing) {
        await mutate('event', existing.id, fields);
        toast(t('events.saved'), 'success');
        onclose();
      } else {
        const ev = await create('event', { ...fields, status: 'active' });
        for (const pid of recipientIds) await create('event_recipient', { event_id: ev.id, person_id: pid, budget: null });
        toast(t('events.created'), 'success');
        onclose();
        navigate(`/events/${ev.id}`);
      }
    } catch (err) {
      toast(err instanceof Error ? err.message : String(err), 'error');
    } finally {
      busy = false;
    }
  }
</script>

<form class="space-y-4" onsubmit={submit} novalidate data-testid="event-form">
  <fieldset>
    <legend class="label">{t('events.kind')}</legend>
    <div class="flex flex-wrap gap-2">
      {#each EVENT_KINDS as k (k)}
        <button type="button" class="chip" aria-pressed={kind === k} data-testid="event-kind-{k}" onclick={() => applyKind(k)}>{kindLabel(k)}</button>
      {/each}
    </div>
  </fieldset>

  <div class="grid gap-4 sm:grid-cols-2">
    <Field label={t('field.name')} id="ef-name" error={errors.name} required class="sm:col-span-2">
      <input id="ef-name" class="input" bind:value={name} maxlength="200" required oninput={() => (touchedName = true)} data-testid="event-name" />
    </Field>
    {#if !existing}
      <Field label={t('events.year')} id="ef-year">
        <input id="ef-year" class="input" type="number" min="1900" max="2200" bind:value={year} data-testid="event-year" />
      </Field>
    {/if}
    <Field label={t('field.date')} id="ef-date" error={errors.date} hint={kind === 'yule' ? t('events.yuleHint') : undefined} required>
      <input id="ef-date" class="input" type="date" bind:value={date} required oninput={() => (touchedDate = true)} data-testid="event-date" />
    </Field>
    <Field label={t('field.budget')} id="ef-budget" error={errors.budget}>
      <MoneyInput id="ef-budget" bind:value={budget} bind:invalid={budgetInvalid} testid="event-budget" />
    </Field>
    {#if kind === 'birthday' || kind === 'nameday' || kind === 'anniversary'}
      <Field label={t('events.aboutPerson')} id="ef-person">
        <select id="ef-person" class="select" bind:value={personId} onchange={suggestFromPerson} data-testid="event-person">
          <option value="">–</option>
          {#each view.activePeople as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
        </select>
      </Field>
    {/if}
    <Field label={t('events.season')} id="ef-season">
      <select id="ef-season" class="select" bind:value={seasonId} data-testid="event-season">
        <option value="">{t('events.noSeason')}</option>
        {#each view.seasons as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
      </select>
    </Field>
  </div>

  <div class="grid gap-4 sm:grid-cols-2">
    <fieldset>
      <legend class="label">{t('events.icon')}</legend>
      <div class="flex flex-wrap gap-1.5">
        {#each EVENT_ICONS as ic (ic)}
          <button type="button" class="btn btn-icon btn-sm" aria-pressed={icon === ic} aria-label={ic} class:btn-primary={icon === ic} onclick={() => (icon = ic)}><Icon name={ic} size={18} /></button>
        {/each}
      </div>
    </fieldset>
    <div>
      <label class="label" for="ef-color">{t('events.color')}</label>
      <input id="ef-color" type="color" class="h-10 w-20 cursor-pointer rounded-lg border border-line bg-surface p-1" bind:value={color} />
      <label class="mt-2 flex items-center gap-2"><input type="checkbox" class="size-5" bind:checked={recurring} />{t('events.recurring')}</label>
    </div>
  </div>

  {#if !existing}
    <CheckList legend={t('events.initialRecipients')} items={personItems} bind:selected={recipientIds} testid="event-recipients" />
  {/if}

  <Field label={t('field.notes')} id="ef-notes">
    <textarea id="ef-notes" class="textarea" maxlength="10000" bind:value={notes}></textarea>
  </Field>

  <div class="flex flex-wrap justify-end gap-2">
    <button type="button" class="btn" onclick={onclose}>{t('common.cancel')}</button>
    <button type="submit" class="btn btn-primary" disabled={busy} data-testid="event-save">{existing ? t('common.save') : t('events.create')}</button>
  </div>
</form>
