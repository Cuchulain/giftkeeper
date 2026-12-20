<script lang="ts">
  import { ArrowRight, EyeOff, ExternalLink, Lock, Pencil, Trash2, Users, X } from '@lucide/svelte';
  import { photoUrl } from '../lib/api';
  import { auth } from '../lib/auth.svelte';
  import { isPending, mutate, remove, store } from '../lib/data.svelte';
  import { formatDate, formatDateTime } from '../lib/dates';
  import { allocateGiftMoney, giftMoney, giftTotal } from '../lib/finance';
  import { intlLocale, t } from '../lib/i18n/index.svelte';
  import { eventStatusLabel, nextStatus, paymentLabel, priorityLabel, statusLabel, visibilityLabel } from '../lib/labels';
  import { formatMoney } from '../lib/money';
  import { createModel } from '../lib/readmodels.svelte';
  import { navigate } from '../lib/router.svelte';
  import { setGiftStatus } from '../lib/giftActions';
  import { toast } from '../lib/toast.svelte';
  import { PAYMENT_STATUSES, type GiftHistoryEntry, type UserPublic } from '../lib/types';
  import { personName, view } from '../lib/view.svelte';
  import Modal from './Modal.svelte';
  import StatusMenu from './StatusMenu.svelte';

  let { giftId, onclose }: { giftId: string; onclose: () => void } = $props();

  const gift = $derived(store.gift.get(giftId));
  const event = $derived(gift?.event_id ? store.event.get(gift.event_id) : undefined);
  const isOwner = $derived(gift?.owner_id === auth.user?.id);
  const money = $derived(gift ? giftMoney(gift) : null);
  const total = $derived(gift ? giftTotal(gift) : 0);
  const shares = $derived(gift && gift.recipients.length > 1 ? allocateGiftMoney(gift) : []);
  const history = createModel<GiftHistoryEntry[]>(() => (gift && gift.version > 0 ? `/gifts/${giftId}/history` : null));
  const users = createModel<UserPublic[]>(() => (isOwner && gift?.visibility !== 'private' && (gift?.shared_with.length ?? 0) > 0 ? '/users' : null));
  const sharedNames = $derived(
    (gift?.shared_with ?? []).map((id) => users.data?.find((u) => u.id === id)?.display_name ?? '…')
  );
  const eventOptions = $derived(view.events.filter((e) => e.status !== 'archived' || e.id === gift?.event_id));
  const next = $derived(gift ? nextStatus(gift.status) : null);

  let confirmDelete = $state(false);

  function safeHref(u: string | null): string | null {
    return u && /^https?:\/\//i.test(u) ? u : null;
  }

  async function removeGift() {
    confirmDelete = false;
    await remove('gift', giftId);
    toast(t('gift.deleted'), 'success');
    navigate('/gifts');
  }
</script>

{#if !gift}
  <div class="card card-pad" data-testid="gift-detail-missing">
    <p>{t('gift.notFound')}</p>
    <p class="mt-2"><a href="/gifts">{t('gift.backToList')}</a></p>
  </div>
{:else}
  <article class="card card-pad space-y-4" data-testid="gift-detail" data-gift-id={gift.id}>
    <header class="space-y-2">
      <div class="flex items-start justify-between gap-2">
        <h2 class="min-w-0 text-xl font-semibold break-words" data-testid="gift-detail-title">{gift.title}</h2>
        <button type="button" class="btn btn-ghost btn-icon shrink-0" aria-label={t('common.close')} onclick={onclose} data-testid="gift-detail-close">
          <X size={20} aria-hidden="true" />
        </button>
      </div>
      <div class="flex flex-wrap items-center gap-2">
        <StatusMenu {gift} />
        {#if gift.priority !== 'normal'}<span class="badge" class:badge-gold={gift.priority === 'high'}>{priorityLabel(gift.priority)}</span>{/if}
        <span class="badge" title={t(`visibility.${gift.visibility}.hint`)}>
          {#if gift.visibility === 'private'}<Lock size={12} aria-hidden="true" />{:else if gift.visibility === 'selected'}<Users size={12} aria-hidden="true" />{/if}
          {visibilityLabel(gift.visibility)}
        </span>
        {#if isPending('gift', gift.id)}<span class="badge badge-gold">{t('sync.waiting')}</span>{/if}
      </div>
      <div class="flex flex-wrap gap-2">
        {#if next}
          <button type="button" class="btn btn-sm btn-primary" data-testid="gift-advance" onclick={() => next && setGiftStatus(gift.id, next).then(() => toast(t('gift.statusChanged', { status: statusLabel(next) }), 'success'))}>
            <ArrowRight size={15} aria-hidden="true" />{t('gift.markAs', { status: statusLabel(next) })}
          </button>
        {/if}
        <a href="/gifts/{gift.id}/edit" class="btn btn-sm" data-testid="gift-edit"><Pencil size={15} aria-hidden="true" />{t('common.edit')}</a>
        {#if isOwner}
          <button type="button" class="btn btn-sm btn-danger" data-testid="gift-delete" onclick={() => (confirmDelete = true)}><Trash2 size={15} aria-hidden="true" />{t('common.delete')}</button>
        {/if}
      </div>
    </header>

    {#if gift.photo_id}
      <img src={photoUrl(gift.photo_id, 'full')} alt={t('gift.photoAlt')} class="max-h-72 w-full rounded-xl border border-line object-contain bg-surface-2" loading="lazy" />
    {/if}

    {#if gift.description}<p class="whitespace-pre-line">{gift.description}</p>{/if}

    <dl class="grid grid-cols-[minmax(7rem,auto)_1fr] gap-x-4 gap-y-2 text-sm">
      <dt class="text-muted">{t('gift.recipients')}</dt>
      <dd>
        {#if gift.recipients.length === 0}<span class="text-muted">{t('gift.noRecipients')}</span>
        {:else}
          <ul class="m-0 list-none p-0">
            {#each gift.recipients as r (r.person_id)}
              <li><a href="/people/{r.person_id}">{personName(r.person_id)}</a>
                {#if shares.length}<span class="text-muted">{' – '}{formatMoney(shares.find((s) => s.person_id === r.person_id)?.money.expected ?? 0, intlLocale())}</span>{/if}
              </li>
            {/each}
          </ul>
          {#if gift.recipients.length > 1}<span class="hint">{gift.split_mode === 'manual' ? t('gift.split.manual') : t('gift.split.equal')}</span>{/if}
        {/if}
      </dd>

      <dt class="text-muted">{t('field.event_id')}</dt>
      <dd>
        {#if event}<a href="/events/{event.id}">{event.name}</a> <span class="text-muted">({formatDate(event.date, intlLocale())}{event.status !== 'active' ? `, ${eventStatusLabel(event.status)}` : ''})</span>{:else}<span class="text-muted">{t('gift.noEvent')}</span>{/if}
        <label class="mt-1 block">
          <span class="sr-only">{t('gift.moveToEvent')}</span>
          <select
            class="select !min-h-9 text-sm"
            data-testid="gift-move-event"
            value={gift.event_id ?? ''}
            onchange={(e) => {
              const v = e.currentTarget.value;
              void mutate('gift', gift.id, { event_id: v || null }).then(() => toast(t('gift.moved'), 'success'));
            }}
          >
            <option value="">{t('gift.noEvent')}</option>
            {#each eventOptions as ev (ev.id)}<option value={ev.id}>{ev.name} ({ev.year})</option>{/each}
          </select>
        </label>
      </dd>

      {#if gift.category}<dt class="text-muted">{t('field.category')}</dt><dd>{gift.category}</dd>{/if}
      {#if gift.store}<dt class="text-muted">{t('field.store')}</dt><dd>{gift.store}</dd>{/if}
      {#if safeHref(gift.url)}
        <dt class="text-muted">{t('field.url')}</dt>
        <dd class="break-all"><a href={safeHref(gift.url)} target="_blank" rel="noopener noreferrer" class="inline-flex items-center gap-1">{gift.url}<ExternalLink size={13} aria-hidden="true" /></a></dd>
      {/if}
      {#if gift.order_number}<dt class="text-muted">{t('field.order_number')}</dt><dd>{gift.order_number}</dd>{/if}
      {#if safeHref(gift.tracking_url)}
        <dt class="text-muted">{t('field.tracking_url')}</dt>
        <dd class="break-all"><a href={safeHref(gift.tracking_url)} target="_blank" rel="noopener noreferrer" class="inline-flex items-center gap-1">{t('gift.track')}<ExternalLink size={13} aria-hidden="true" /></a></dd>
      {/if}
      {#if gift.ordered_at}<dt class="text-muted">{t('field.ordered_at')}</dt><dd>{formatDate(gift.ordered_at, intlLocale())}</dd>{/if}
      {#if gift.expected_delivery_at}<dt class="text-muted">{t('field.expected_delivery_at')}</dt><dd>{formatDate(gift.expected_delivery_at, intlLocale())}</dd>{/if}
      {#if gift.delivered_at}<dt class="text-muted">{t('field.delivered_at')}</dt><dd>{formatDate(gift.delivered_at, intlLocale())}</dd>{/if}
      {#if gift.hiding_place}<dt class="text-muted">{t('field.hiding_place')}</dt><dd>{gift.hiding_place}</dd>{/if}
      {#if gift.purchased_by}<dt class="text-muted">{t('field.purchased_by')}</dt><dd>{gift.purchased_by}</dd>{/if}
      {#if gift.wrapped_by}<dt class="text-muted">{t('field.wrapped_by')}</dt><dd>{gift.wrapped_by}</dd>{/if}
    </dl>

    <section aria-labelledby="gd-money" class="rounded-xl bg-surface-2 p-3">
      <h3 id="gd-money" class="mb-2 text-sm font-semibold">{t('gift.form.money')}</h3>
      <dl class="grid grid-cols-[1fr_auto] gap-x-4 gap-y-1 text-sm">
        <dt class="text-muted">{t('field.estimated_price')}</dt><dd class="num">{formatMoney(gift.estimated_price, intlLocale())}</dd>
        <dt class="text-muted">{t('field.actual_price')}</dt><dd class="num">{formatMoney(gift.actual_price, intlLocale())}</dd>
        <dt class="text-muted">{t('field.shipping_cost')}</dt><dd class="num">{formatMoney(gift.shipping_cost, intlLocale())}</dd>
        <dt class="font-semibold">{t('gift.total')}</dt><dd class="num font-semibold" data-testid="gift-detail-total">{formatMoney(total, intlLocale())}</dd>
        {#if money && money.refunded > 0}
          <dt class="text-muted">{t('field.refunded_amount')}</dt><dd class="num">{formatMoney(money.refunded, intlLocale())}</dd>
          <dt class="text-muted">{t('finance.netPaid')}</dt><dd class="num">{formatMoney(money.net_paid, intlLocale())}</dd>
        {/if}
      </dl>
      <div class="mt-3" role="radiogroup" aria-label={t('field.payment_status')}>
        <div class="flex flex-wrap gap-1.5">
          {#each PAYMENT_STATUSES as p (p)}
            <button
              type="button"
              role="radio"
              aria-checked={gift.payment_status === p}
              class="chip"
              class:active={gift.payment_status === p}
              data-testid="payment-{p}"
              onclick={() => mutate('gift', gift.id, { payment_status: p })}
            >{paymentLabel(p)}</button>
          {/each}
        </div>
      </div>
    </section>

    {#if isOwner}
      {#if gift.shared_with.length > 0}
        <p class="flex items-start gap-2 text-sm"><EyeOff size={16} class="mt-0.5 shrink-0" aria-hidden="true" />{t('gift.sharedWithList', { names: sharedNames.join(', ') || '–' })}</p>
      {/if}
      {#if gift.private_note}
        <section class="rounded-xl border border-line p-3" aria-labelledby="gd-note">
          <h3 id="gd-note" class="mb-1 flex items-center gap-1.5 text-sm font-semibold"><Lock size={14} aria-hidden="true" />{t('field.private_note')}</h3>
          <p class="whitespace-pre-line text-sm">{gift.private_note}</p>
        </section>
      {/if}
    {/if}

    <section aria-labelledby="gd-history">
      <h3 id="gd-history" class="mb-1 text-sm font-semibold">{t('gift.history')}</h3>
      {#if history.data && history.data.length > 0}
        <ol class="m-0 list-none space-y-1 p-0 text-sm" data-testid="gift-history">
          {#each history.data as h (h.id)}
            <li>
              <span class="text-muted">{formatDateTime(h.changed_at, intlLocale())}</span>
              {h.from_status ? `${statusLabel(h.from_status)} → ` : ''}<strong>{statusLabel(h.to_status)}</strong>
              {#if h.changed_by_name}<span class="text-muted">{' · '}{h.changed_by_name}</span>{/if}
            </li>
          {/each}
        </ol>
      {:else}
        <p class="text-sm text-muted">{history.loading ? t('common.loading') : t('gift.historyEmpty')}</p>
      {/if}
    </section>
  </article>

  <Modal bind:open={confirmDelete} title={t('gift.deleteTitle')} testid="gift-delete-dialog">
    <p>{t('gift.deleteConfirm', { title: gift.title })}</p>
    {#snippet footer()}
      <button type="button" class="btn" onclick={() => (confirmDelete = false)}>{t('common.cancel')}</button>
      <button type="button" class="btn btn-danger" data-testid="gift-delete-confirm" onclick={removeGift}>{t('common.delete')}</button>
    {/snippet}
  </Modal>
{/if}
