<script lang="ts">
  import { create, mutate, store } from '../lib/data.svelte';
  import { currentYear } from '../lib/dates';
  import { t } from '../lib/i18n/index.svelte';
  import { navigate } from '../lib/router.svelte';
  import { toast } from '../lib/toast.svelte';
  import Field from './Field.svelte';
  import MoneyInput from './MoneyInput.svelte';

  let { seasonId, onclose }: { seasonId?: string; onclose: () => void } = $props();
  const existing = seasonId ? store.season.get(seasonId) : undefined;

  let year = $state(existing?.year ?? currentYear());
  let name = $state(existing?.name ?? `${t('seasons.defaultName')} ${currentYear()}`);
  let budget = $state<number | null>(existing?.budget ?? null);
  let notes = $state(existing?.notes ?? '');
  let budgetInvalid = $state(false);
  let errors = $state<Record<string, string>>({});

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    const errs: Record<string, string> = {};
    if (name.trim() === '') errs.name = 'required';
    if (!Number.isInteger(year) || year < 1900 || year > 2200) errs.year = 'out_of_range';
    if (budgetInvalid) errs.budget = 'invalid';
    errors = errs;
    if (Object.keys(errs).length) return;
    const fields = { name: name.trim(), year, budget, notes: notes.trim() === '' ? null : notes.trim() };
    if (existing) {
      await mutate('season', existing.id, fields);
      toast(t('seasons.saved'), 'success');
      onclose();
    } else {
      const s = await create('season', { ...fields, archived: false });
      toast(t('seasons.created'), 'success');
      onclose();
      navigate(`/seasons/${s.id}`);
    }
  }
</script>

<form class="space-y-4" onsubmit={submit} novalidate data-testid="season-form">
  <Field label={t('field.name')} id="sf-name" error={errors.name} required>
    <input id="sf-name" class="input" bind:value={name} maxlength="200" required data-testid="season-name" />
  </Field>
  <div class="grid gap-4 sm:grid-cols-2">
    <Field label={t('events.year')} id="sf-year" error={errors.year} required>
      <input id="sf-year" class="input" type="number" min="1900" max="2200" bind:value={year} data-testid="season-year" />
    </Field>
    <Field label={t('field.budget')} id="sf-budget" error={errors.budget} hint={t('seasons.budgetHint')}>
      <MoneyInput id="sf-budget" bind:value={budget} bind:invalid={budgetInvalid} testid="season-budget-input" />
    </Field>
  </div>
  <Field label={t('field.notes')} id="sf-notes"><textarea id="sf-notes" class="textarea" maxlength="10000" bind:value={notes}></textarea></Field>
  <div class="flex justify-end gap-2">
    <button type="button" class="btn" onclick={onclose}>{t('common.cancel')}</button>
    <button type="submit" class="btn btn-primary" data-testid="season-save">{existing ? t('common.save') : t('seasons.create')}</button>
  </div>
</form>
