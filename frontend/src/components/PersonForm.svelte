<script lang="ts">
  import { Camera } from '@lucide/svelte';
  import { ApiError, isNetworkError, photoUrl, upload } from '../lib/api';
  import { create, mutate, store } from '../lib/data.svelte';
  import { isValidDate, monthDay, monthDayToInput, parseMonthDay } from '../lib/dates';
  import { t } from '../lib/i18n/index.svelte';
  import { navigate } from '../lib/router.svelte';
  import { toast } from '../lib/toast.svelte';
  import type { Person } from '../lib/types';
  import { groupLabel, view } from '../lib/view.svelte';
  import Avatar from './Avatar.svelte';
  import Field from './Field.svelte';
  import MoneyInput from './MoneyInput.svelte';

  let { personId, initialGroupId, onclose }: { personId?: string; initialGroupId?: string; onclose: () => void } = $props();

  const existing = personId ? store.person.get(personId) : undefined;
  const own = $derived(!!existing && existing.id === view.myPersonId);
  const nz = (s: string | null | undefined) => s ?? '';
  const blank = (s: string): string | null => (s.trim() === '' ? null : s.trim());

  const birthMd = monthDay(existing?.birth_date);
  let name = $state(existing?.name ?? '');
  let nickname = $state(nz(existing?.nickname));
  let groupId = $state(existing?.group_id ?? initialGroupId ?? view.groups[0]?.id ?? '');
  let unknownYear = $state(!!birthMd && birthMd.year === null);
  let birthDate = $state(birthMd && birthMd.year !== null ? (existing?.birth_date ?? '') : '');
  let birthMonthDay = $state(birthMd && birthMd.year === null ? monthDayToInput(existing?.birth_date) : '');
  let nameDay = $state(monthDayToInput(existing?.name_day));
  let interests = $state(nz(existing?.interests));
  let favoriteColors = $state(nz(existing?.favorite_colors));
  let clothing = $state(nz(existing?.clothing_size));
  let shoe = $state(nz(existing?.shoe_size));
  let budget = $state<number | null>(existing?.default_budget ?? null);
  let notes = $state(nz(existing?.notes));
  let photoId = $state<string | null>(existing?.photo_id ?? null);
  let avatarColor = $state<string | null>(existing?.avatar_color ?? null);
  let errors = $state<Record<string, string>>({});
  let budgetInvalid = $state(false);
  let uploading = $state(false);

  async function onPhoto(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    uploading = true;
    try {
      photoId = (await upload<{ id: string }>('/photos', 'file', file)).id;
    } catch (err) {
      toast(isNetworkError(err) ? t('gift.photoOffline') : err instanceof ApiError && err.code === 'too_large' ? t('gift.photoTooLarge') : String(err), 'error');
    } finally {
      uploading = false;
      input.value = '';
    }
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    const errs: Record<string, string> = {};
    if (name.trim() === '') errs.name = 'required';
    let birth: string | null = null;
    if (unknownYear) {
      if (birthMonthDay.trim() !== '') {
        birth = parseMonthDay(birthMonthDay);
        if (!birth) errs.birth_date = 'invalid';
      }
    } else if (birthDate !== '') {
      if (isValidDate(birthDate)) birth = birthDate;
      else errs.birth_date = 'invalid';
    }
    let nd: string | null = null;
    if (nameDay.trim() !== '') {
      nd = parseMonthDay(nameDay);
      if (!nd) errs.name_day = 'invalid';
    }
    if (budgetInvalid) errs.default_budget = 'invalid';
    errors = errs;
    if (Object.keys(errs).length) return;
    const fields: Partial<Person> = {
      name: name.trim(),
      nickname: blank(nickname),
      group_id: groupId || null,
      birth_date: birth,
      name_day: nd,
      interests: blank(interests),
      favorite_colors: blank(favoriteColors),
      clothing_size: blank(clothing),
      shoe_size: blank(shoe),
      notes: blank(notes),
      photo_id: photoId,
      avatar_color: avatarColor
    };
    if (!own) fields.default_budget = budget;
    if (existing) {
      await mutate('person', existing.id, fields);
      toast(t('people.saved'), 'success');
      onclose();
    } else {
      const p = await create('person', { ...fields, archived: false });
      toast(t('people.created'), 'success');
      onclose();
      navigate(`/people/${p.id}`);
    }
  }
</script>

<form class="space-y-4" onsubmit={submit} novalidate data-testid="person-form">
  <div class="flex flex-wrap items-center gap-4">
    <Avatar person={{ name: name || '?', photo_id: photoId, avatar_color: avatarColor }} size={64} />
    <div class="flex flex-wrap gap-2">
      <label class="btn btn-sm cursor-pointer">
        <Camera size={15} aria-hidden="true" />{photoId ? t('gift.photoReplace') : t('gift.photoAdd')}
        <input type="file" accept="image/jpeg,image/png,image/webp" class="sr-only" disabled={uploading} onchange={onPhoto} />
      </label>
      {#if photoId}<button type="button" class="btn btn-sm" onclick={() => (photoId = null)}>{t('gift.photoRemove')}</button>{/if}
      <label class="btn btn-sm cursor-pointer">
        {t('people.avatarColor')}
        <input type="color" class="ml-1 size-6 cursor-pointer border-0 bg-transparent p-0" value={avatarColor ?? '#2f5d50'} oninput={(e) => (avatarColor = e.currentTarget.value)} />
      </label>
      {#if avatarColor}<button type="button" class="btn btn-sm" onclick={() => (avatarColor = null)}>{t('people.avatarAuto')}</button>{/if}
    </div>
  </div>
  {#if photoId}<img src={photoUrl(photoId, 'thumb')} alt="" class="hidden" />{/if}

  <div class="grid gap-4 sm:grid-cols-2">
    <Field label={t('field.name')} id="pf-name" error={errors.name} required>
      <input id="pf-name" class="input" bind:value={name} maxlength="200" required data-testid="person-name" />
    </Field>
    <Field label={t('field.nickname')} id="pf-nick"><input id="pf-nick" class="input" bind:value={nickname} maxlength="200" /></Field>
    <Field label={t('field.group_id')} id="pf-group">
      <select id="pf-group" class="select" bind:value={groupId} data-testid="person-group">
        <option value="">{t('people.noGroup')}</option>
        {#each view.groups as g (g.id)}<option value={g.id}>{groupLabel(g)}</option>{/each}
      </select>
    </Field>
    <div>
      {#if unknownYear}
        <Field label={t('field.birth_date')} id="pf-birth-md" error={errors.birth_date} hint={t('people.monthDayHint')}>
          <input id="pf-birth-md" class="input" placeholder="24. 12." bind:value={birthMonthDay} />
        </Field>
      {:else}
        <Field label={t('field.birth_date')} id="pf-birth" error={errors.birth_date}>
          <input id="pf-birth" class="input" class:is-empty={!birthDate} type="date" bind:value={birthDate} data-testid="person-birth" />
        </Field>
      {/if}
      <label class="mt-1 flex items-center gap-2 text-sm"><input type="checkbox" class="size-4" bind:checked={unknownYear} />{t('people.unknownYear')}</label>
    </div>
    <Field label={t('field.name_day')} id="pf-nd" error={errors.name_day} hint={t('people.monthDayHint')}>
      <input id="pf-nd" class="input" placeholder="24. 12." bind:value={nameDay} />
    </Field>
    <Field label={t('field.default_budget')} id="pf-budget" error={errors.default_budget} hint={own ? t('people.ownBudgetHidden') : undefined}>
      <MoneyInput id="pf-budget" bind:value={budget} bind:invalid={budgetInvalid} disabled={own} testid="person-budget" />
    </Field>
    <Field label={t('field.clothing_size')} id="pf-cl"><input id="pf-cl" class="input" bind:value={clothing} maxlength="200" /></Field>
    <Field label={t('field.shoe_size')} id="pf-shoe"><input id="pf-shoe" class="input" bind:value={shoe} maxlength="200" /></Field>
  </div>
  <Field label={t('field.interests')} id="pf-int"><textarea id="pf-int" class="textarea" maxlength="10000" bind:value={interests}></textarea></Field>
  <Field label={t('field.favorite_colors')} id="pf-col"><input id="pf-col" class="input" bind:value={favoriteColors} maxlength="10000" /></Field>
  <Field label={t('field.notes')} id="pf-notes"><textarea id="pf-notes" class="textarea" maxlength="10000" bind:value={notes}></textarea></Field>
  <div class="flex justify-end gap-2">
    <button type="button" class="btn" onclick={onclose}>{t('common.cancel')}</button>
    <button type="submit" class="btn btn-primary" disabled={uploading} data-testid="person-save">{existing ? t('common.save') : t('people.create')}</button>
  </div>
</form>
