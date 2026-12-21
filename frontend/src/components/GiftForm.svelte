<script lang="ts">
  import { Camera, Trash2, TriangleAlert } from '@lucide/svelte';
  import { ApiError, isNetworkError, photoUrl, upload } from '../lib/api';
  import { auth } from '../lib/auth.svelte';
  import { create, mutate, store } from '../lib/data.svelte';
  import { today } from '../lib/dates';
  import { splitPreview } from '../lib/finance';
  import { formatMoney } from '../lib/money';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { createModel } from '../lib/readmodels.svelte';
  import { eventStatusLabel, paymentLabel, priorityLabel, statusLabel, visibilityLabel } from '../lib/labels';
  import { navigate } from '../lib/router.svelte';
  import { toast } from '../lib/toast.svelte';
  import { GIFT_STATUSES, PAYMENT_STATUSES, PRIORITIES, VISIBILITIES, type Gift, type GiftStatus, type Priority, type UserPublic, type Visibility } from '../lib/types';
  import { personName, view } from '../lib/view.svelte';
  import CheckList from './CheckList.svelte';
  import Field from './Field.svelte';
  import MoneyInput from './MoneyInput.svelte';

  interface Props {
    giftId?: string;
    initial?: Partial<{ title: string; url: string; event_id: string; person_id: string; status: GiftStatus; description: string }>;
    oncancel: () => void;
    /** Where to go after saving (validated app path); defaults to the gift detail. */
    returnTo?: string;
  }
  let { giftId, initial = {}, oncancel, returnTo }: Props = $props();

  const existing = giftId ? store.gift.get(giftId) : undefined;
  const isOwner = !existing || existing.owner_id === auth.user?.id;

  const nz = (s: string | null | undefined) => s ?? '';
  const blank = (s: string): string | null => (s.trim() === '' ? null : s.trim());

  let title = $state(existing?.title ?? initial.title ?? '');
  let description = $state(nz(existing?.description ?? initial.description));
  let eventId = $state(existing?.event_id ?? initial.event_id ?? '');
  let category = $state(nz(existing?.category));
  let priority = $state<Priority>(existing?.priority ?? 'normal');
  let status = $state<GiftStatus>(existing?.status ?? initial.status ?? 'idea');
  let estimated = $state<number | null>(existing?.estimated_price ?? null);
  let actual = $state<number | null>(existing?.actual_price ?? null);
  let shipping = $state<number | null>(existing?.shipping_cost ?? null);
  let refunded = $state<number | null>(existing?.refunded_amount ?? null);
  let payment = $state(existing?.payment_status ?? 'unpaid');
  let storeName = $state(nz(existing?.store));
  let url = $state(nz(existing?.url ?? initial.url));
  let orderNumber = $state(nz(existing?.order_number));
  let trackingUrl = $state(nz(existing?.tracking_url));
  let orderedAt = $state(nz(existing?.ordered_at));
  let expectedAt = $state(nz(existing?.expected_delivery_at));
  let deliveredAt = $state(nz(existing?.delivered_at));
  let hidingPlace = $state(nz(existing?.hiding_place));
  let purchasedBy = $state(nz(existing?.purchased_by));
  let wrappedBy = $state(nz(existing?.wrapped_by));
  let photoId = $state<string | null>(existing?.photo_id ?? null);
  let visibility = $state<Visibility>(existing?.visibility ?? 'shared');
  let sharedWith = $state<string[]>(existing?.shared_with ?? []);
  let privateNote = $state(nz(existing?.private_note));
  let splitMode = $state<'equal' | 'manual'>(existing?.split_mode ?? 'equal');
  let recipientIds = $state<string[]>(existing?.recipients.map((r) => r.person_id) ?? (initial.person_id ? [initial.person_id] : []));
  let shares = $state<Record<string, number | null>>(Object.fromEntries((existing?.recipients ?? []).map((r) => [r.person_id, r.share_amount])));
  let invalid = $state<Record<string, boolean>>({});
  let errors = $state<Record<string, string>>({});
  let busy = $state(false);
  let uploading = $state(false);

  const users = createModel<UserPublic[]>(() => '/users');

  const total = $derived((actual ?? estimated ?? 0) + (shipping ?? 0));
  const preview = $derived(
    recipientIds.length > 1
      ? splitPreview(
          total,
          splitMode,
          recipientIds.map((id) => ({ person_id: id, share_amount: shares[id] ?? null }))
        )
      : []
  );

  const peopleItems = $derived(
    view.people
      .filter((p) => !p.archived || recipientIds.includes(p.id))
      .map((p) => ({ id: p.id, label: p.name + (p.archived ? ` (${t('people.archivedTag')})` : '') }))
  );
  const userItems = $derived(
    (users.data ?? []).filter((u) => !u.disabled && u.id !== (existing?.owner_id ?? auth.user?.id)).map((u) => ({ id: u.id, label: u.display_name }))
  );
  const eventOptions = $derived(view.events.filter((e) => e.status !== 'archived' || e.id === eventId));
  const categories = $derived([...new Set(view.gifts.map((g) => g.category).filter((c): c is string => !!c))].sort());

  /** Users picked for sharing who are linked to a recipient: sharing reveals the surprise to them. */
  const surpriseRisk = $derived(
    visibility !== 'private'
      ? (users.data ?? []).filter((u) => sharedWith.includes(u.id) && u.person_id && recipientIds.includes(u.person_id))
      : []
  );

  const selectedEvent = $derived(eventId ? store.event.get(eventId) : undefined);
  const eventRecipientIds = $derived(selectedEvent ? (view.recipientsByEvent.get(selectedEvent.id) ?? []).map((r) => r.person_id) : []);
  const canAddEventRecipients = $derived(eventRecipientIds.some((id) => !recipientIds.includes(id)));

  function validUrl(s: string): boolean {
    if (s.trim() === '') return true;
    try {
      const u = new URL(s.trim());
      return u.protocol === 'http:' || u.protocol === 'https:';
    } catch {
      return false;
    }
  }

  async function onPhoto(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    uploading = true;
    try {
      const res = await upload<{ id: string }>('/photos', 'file', file);
      photoId = res.id;
    } catch (err) {
      toast(isNetworkError(err) ? t('gift.photoOffline') : err instanceof ApiError && err.code === 'too_large' ? t('gift.photoTooLarge') : err instanceof Error ? err.message : String(err), 'error');
    } finally {
      uploading = false;
      input.value = '';
    }
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (busy) return;
    const errs: Record<string, string> = {};
    if (title.trim() === '') errs.title = 'required';
    if (title.trim().length > 200) errs.title = 'too_long';
    if (!validUrl(url)) errs.url = 'invalid';
    if (!validUrl(trackingUrl)) errs.tracking_url = 'invalid';
    for (const [k, bad] of Object.entries(invalid)) if (bad) errs[k] = 'invalid';
    if (splitMode === 'manual' && recipientIds.length > 1 && recipientIds.some((id) => shares[id] === null || shares[id] === undefined)) errs.split = 'required';
    if (refunded !== null && refunded > total && (payment !== 'unpaid')) errs.refunded_amount = 'out_of_range';
    errors = errs;
    if (Object.keys(errs).length > 0) {
      queueMicrotask(() => document.querySelector<HTMLElement>('[role="alert"]')?.scrollIntoView({ block: 'center' }));
      return;
    }
    busy = true;
    try {
      const fields: Partial<Gift> = {
        title: title.trim(),
        description: blank(description),
        event_id: eventId || null,
        category: blank(category),
        priority,
        estimated_price: estimated,
        actual_price: actual,
        shipping_cost: shipping,
        refunded_amount: payment === 'unpaid' ? null : refunded,
        payment_status: payment,
        store: blank(storeName),
        url: blank(url),
        photo_id: photoId,
        ordered_at: orderedAt || null,
        expected_delivery_at: expectedAt || null,
        delivered_at: deliveredAt || null,
        order_number: blank(orderNumber),
        tracking_url: blank(trackingUrl),
        hiding_place: blank(hidingPlace),
        purchased_by: blank(purchasedBy),
        wrapped_by: blank(wrappedBy),
        status,
        split_mode: recipientIds.length > 1 ? splitMode : 'equal',
        recipients: recipientIds.map((id) => ({
          person_id: id,
          share_amount: splitMode === 'manual' && recipientIds.length > 1 ? (shares[id] ?? 0) : null
        }))
      };
      if (isOwner) {
        fields.visibility = visibility;
        fields.shared_with = visibility === 'private' ? [] : sharedWith;
        fields.private_note = blank(privateNote);
      }
      if (existing) {
        await mutate('gift', existing.id, fields);
        toast(t('gift.saved'), 'success');
        navigate(returnTo ?? `/gifts/${existing.id}`, { replace: !!returnTo });
      } else {
        const created = await create('gift', fields);
        toast(t('gift.created'), 'success');
        navigate(returnTo ?? `/gifts/${created.id}`, { replace: !!returnTo });
      }
    } catch (err) {
      toast(err instanceof Error ? err.message : String(err), 'error');
    } finally {
      busy = false;
    }
  }

  function addEventRecipients() {
    recipientIds = [...new Set([...recipientIds, ...eventRecipientIds])];
  }
</script>

<form class="space-y-6 [&>section+section]:border-t [&>section+section]:border-line [&>section+section]:pt-6" onsubmit={submit} novalidate data-testid="gift-form">
  <section class="space-y-4" aria-labelledby="gf-basic">
    <h2 id="gf-basic" class="text-lg font-semibold">{t('gift.form.basic')}</h2>
    <Field label={t('field.title')} id="gf-title" error={errors.title} required>
      <input id="gf-title" class="input" bind:value={title} maxlength="200" required aria-invalid={!!errors.title} data-testid="gift-title" />
    </Field>

    <div class="space-y-2">
      <CheckList legend={t('gift.recipients')} items={peopleItems} bind:selected={recipientIds} testid="gift-recipients" />
      {#if canAddEventRecipients}
        <button type="button" class="btn btn-sm" onclick={addEventRecipients}>{t('gift.addEventRecipients')}</button>
      {/if}
      {#if peopleItems.length === 0}<p class="hint">{t('gift.noPeopleHint')} <a href="/people">{t('nav.people')}</a></p>{/if}
    </div>

    <div class="grid gap-4 sm:grid-cols-2">
      <Field label={t('field.event_id')} id="gf-event">
        <select id="gf-event" class="select" bind:value={eventId} data-testid="gift-event">
          <option value="">{t('gift.noEvent')}</option>
          {#each eventOptions as ev (ev.id)}
            <option value={ev.id}>{ev.name} ({ev.year}){ev.status !== 'active' ? ` – ${eventStatusLabel(ev.status)}` : ''}</option>
          {/each}
        </select>
      </Field>
      <Field label={t('field.status')} id="gf-status">
        <select id="gf-status" class="select" bind:value={status} data-testid="gift-status">
          {#each GIFT_STATUSES as s (s)}<option value={s}>{statusLabel(s)}</option>{/each}
        </select>
      </Field>
      <Field label={t('field.priority')} id="gf-priority">
        <select id="gf-priority" class="select" bind:value={priority} data-testid="gift-priority">
          {#each PRIORITIES as p (p)}<option value={p}>{priorityLabel(p)}</option>{/each}
        </select>
      </Field>
      <Field label={t('field.category')} id="gf-category">
        <input id="gf-category" class="input" list="gf-categories" maxlength="200" bind:value={category} data-testid="gift-category" />
        <datalist id="gf-categories">{#each categories as c (c)}<option value={c}></option>{/each}</datalist>
      </Field>
    </div>
  </section>

  <section class="space-y-4" aria-labelledby="gf-money">
    <h2 id="gf-money" class="text-lg font-semibold">{t('gift.form.money')}</h2>
    <div class="grid gap-4 sm:grid-cols-3">
      <Field label={t('field.estimated_price')} id="gf-est" error={invalid.est ? 'invalid' : null}>
        <MoneyInput id="gf-est" bind:value={estimated} bind:invalid={invalid.est} testid="gift-estimated" />
      </Field>
      <Field label={t('field.actual_price')} id="gf-act" error={invalid.act ? 'invalid' : null}>
        <MoneyInput id="gf-act" bind:value={actual} bind:invalid={invalid.act} testid="gift-actual" />
      </Field>
      <Field label={t('field.shipping_cost')} id="gf-ship" error={invalid.ship ? 'invalid' : null}>
        <MoneyInput id="gf-ship" bind:value={shipping} bind:invalid={invalid.ship} testid="gift-shipping" />
      </Field>
    </div>
    <p class="text-sm" data-testid="gift-total">{t('gift.total')}: <strong>{formatMoney(total, intlLocale())}</strong></p>

    <div class="grid gap-4 sm:grid-cols-2">
      <Field label={t('field.payment_status')} id="gf-payment">
        <select id="gf-payment" class="select" bind:value={payment} data-testid="gift-payment">
          {#each PAYMENT_STATUSES as p (p)}<option value={p}>{paymentLabel(p)}</option>{/each}
        </select>
      </Field>
      {#if payment !== 'unpaid'}
        <Field label={t('field.refunded_amount')} id="gf-ref" error={errors.refunded_amount ?? (invalid.ref ? 'invalid' : null)}>
          <MoneyInput id="gf-ref" bind:value={refunded} bind:invalid={invalid.ref} testid="gift-refunded" />
        </Field>
      {/if}
    </div>

    {#if recipientIds.length > 1}
      <fieldset class="rounded-xl border border-line p-3" data-testid="gift-split">
        <legend class="px-1 text-sm font-semibold">{t('gift.split.title')}</legend>
        <div class="mb-2 flex flex-wrap gap-4">
          <label class="flex items-center gap-2"><input type="radio" name="gf-split" value="equal" bind:group={splitMode} data-testid="gift-split-equal" />{t('gift.split.equal')}</label>
          <label class="flex items-center gap-2"><input type="radio" name="gf-split" value="manual" bind:group={splitMode} data-testid="gift-split-manual" />{t('gift.split.manual')}</label>
        </div>
        <ul class="m-0 list-none space-y-2 p-0">
          {#each recipientIds as id (id)}
            {@const part = preview.find((p) => p.person_id === id)}
            <li class="grid grid-cols-[1fr_auto] items-center gap-3 sm:grid-cols-[1fr_9rem_8rem]">
              <span class="truncate">{personName(id)}</span>
              {#if splitMode === 'manual'}
                <MoneyInput id="gf-share-{id}" bind:value={shares[id]} aria-label={t('gift.split.shareOf', { name: personName(id) })} testid="gift-share-{id}" />
              {:else}
                <span class="hidden sm:block"></span>
              {/if}
              <span class="num text-sm" data-testid="gift-preview-{id}">{formatMoney(part?.amount ?? 0, intlLocale())}</span>
            </li>
          {/each}
        </ul>
        {#if errors.split}<p class="field-error" role="alert">{t('gift.split.needAll')}</p>{/if}
        {#if splitMode === 'manual'}
          <p class="hint mt-2">{t('gift.split.manualHint')}</p>
        {/if}
      </fieldset>
    {/if}
  </section>

  <section class="space-y-4" aria-labelledby="gf-order">
    <h2 id="gf-order" class="text-lg font-semibold">{t('gift.form.order')}</h2>
    <div class="grid gap-4 sm:grid-cols-2">
      <Field label={t('field.store')} id="gf-store"><input id="gf-store" class="input" maxlength="200" bind:value={storeName} data-testid="gift-store" /></Field>
      <Field label={t('field.url')} id="gf-url" error={errors.url}><input id="gf-url" class="input" type="url" inputmode="url" bind:value={url} aria-invalid={!!errors.url} data-testid="gift-url" /></Field>
      <Field label={t('field.order_number')} id="gf-ordnum"><input id="gf-ordnum" class="input" maxlength="200" bind:value={orderNumber} /></Field>
      <Field label={t('field.tracking_url')} id="gf-track" error={errors.tracking_url}><input id="gf-track" class="input" type="url" inputmode="url" bind:value={trackingUrl} aria-invalid={!!errors.tracking_url} /></Field>
      <Field label={t('field.ordered_at')} id="gf-ordered"><input id="gf-ordered" class="input" class:is-empty={!orderedAt} type="date" bind:value={orderedAt} max={today()} /></Field>
      <Field label={t('field.expected_delivery_at')} id="gf-expected"><input id="gf-expected" class="input" class:is-empty={!expectedAt} type="date" bind:value={expectedAt} data-testid="gift-expected" /></Field>
      <Field label={t('field.delivered_at')} id="gf-delivered"><input id="gf-delivered" class="input" class:is-empty={!deliveredAt} type="date" bind:value={deliveredAt} /></Field>
      <Field label={t('field.hiding_place')} id="gf-hiding"><input id="gf-hiding" class="input" maxlength="200" bind:value={hidingPlace} /></Field>
      <Field label={t('field.purchased_by')} id="gf-purch"><input id="gf-purch" class="input" maxlength="200" bind:value={purchasedBy} /></Field>
      <Field label={t('field.wrapped_by')} id="gf-wrap"><input id="gf-wrap" class="input" maxlength="200" bind:value={wrappedBy} /></Field>
    </div>
  </section>

  <section class="space-y-4" aria-labelledby="gf-more">
    <h2 id="gf-more" class="text-lg font-semibold">{t('gift.form.more')}</h2>
    <Field label={t('field.description')} id="gf-desc">
      <textarea id="gf-desc" class="textarea" maxlength="10000" bind:value={description} data-testid="gift-description"></textarea>
    </Field>
    <div>
      <span class="label">{t('field.photo')}</span>
      <div class="flex flex-wrap items-center gap-3">
        {#if photoId}
          <img src={photoUrl(photoId, 'thumb')} alt={t('gift.photoAlt')} class="size-20 rounded-xl border border-line object-cover" />
          <button type="button" class="btn btn-sm" onclick={() => (photoId = null)}><Trash2 size={15} aria-hidden="true" />{t('gift.photoRemove')}</button>
        {/if}
        <label class="btn btn-sm cursor-pointer" class:opacity-60={uploading}>
          <Camera size={15} aria-hidden="true" />{photoId ? t('gift.photoReplace') : t('gift.photoAdd')}
          <input type="file" accept="image/jpeg,image/png,image/webp" class="sr-only" disabled={uploading} onchange={onPhoto} data-testid="gift-photo-input" />
        </label>
      </div>
    </div>
  </section>

  {#if isOwner}
    <section class="space-y-4" aria-labelledby="gf-privacy">
      <h2 id="gf-privacy" class="text-lg font-semibold">{t('gift.form.privacy')}</h2>
      <fieldset>
        <legend class="label">{t('field.visibility')}</legend>
        <div class="grid gap-2 sm:grid-cols-3">
          {#each VISIBILITIES as v (v)}
            <label class="flex cursor-pointer items-start gap-2.5 rounded-xl border border-line p-3 transition-colors hover:bg-surface-2 has-checked:border-primary has-checked:bg-primary-soft">
              <input type="radio" class="mt-0.5" name="gf-vis" value={v} bind:group={visibility} data-testid="gift-visibility-{v}" />
              <span class="min-w-0"><span class="font-medium">{visibilityLabel(v)}</span><span class="hint mt-0.5 block">{t(`visibility.${v}.hint`)}</span></span>
            </label>
          {/each}
        </div>
      </fieldset>
      {#if visibility !== 'private'}
        {#if userItems.length === 0}
          <div>
            <p class="label">{t('gift.sharedWith')}</p>
            <p class="hint">{t('gift.noOtherUsers')}</p>
          </div>
        {:else}
          <CheckList legend={t('gift.sharedWith')} items={userItems} bind:selected={sharedWith} testid="gift-shared-with" />
        {/if}
      {/if}
      {#if surpriseRisk.length > 0}
        <p class="flex items-start gap-2 rounded-xl border border-danger bg-danger-soft p-3 text-sm" role="alert" data-testid="gift-surprise-warning">
          <TriangleAlert size={18} class="mt-0.5 shrink-0" aria-hidden="true" />
          <span>{t('gift.surpriseWarning', { names: surpriseRisk.map((u) => u.display_name).join(', ') })}</span>
        </p>
      {/if}
      <Field label={t('field.private_note')} id="gf-note" hint={t('gift.privateNoteHint')}>
        <textarea id="gf-note" class="textarea" maxlength="10000" bind:value={privateNote} data-testid="gift-private-note"></textarea>
      </Field>
    </section>
  {/if}

  <div class="sticky bottom-[calc(4rem+env(safe-area-inset-bottom))] z-10 -mx-4 flex flex-wrap justify-end gap-2 border-t border-line bg-bg/95 px-4 py-3 backdrop-blur lg:static lg:mx-0 lg:border-0 lg:bg-transparent lg:px-0">
    <button type="button" class="btn" onclick={oncancel}>{t('common.cancel')}</button>
    <button type="submit" class="btn btn-primary" disabled={busy || uploading} data-testid="gift-save">{existing ? t('common.save') : t('gift.create')}</button>
  </div>
</form>
