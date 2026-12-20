// Display formatting of record field values (conflict dialog, history, exports).

import { formatDate } from './dates';
import { store } from './data.svelte';
import { hasKey, intlLocale, t } from './i18n/index.svelte';
import { eventStatusLabel, kindLabel, paymentLabel, priorityLabel, statusLabel, visibilityLabel } from './labels';
import { formatMoney } from './money';
import type { EntityName, EventKind, EventStatus, GiftStatus, PaymentStatus, Priority, Visibility } from './types';
import { groupLabel, personName } from './view.svelte';

export const MONEY_FIELDS: readonly string[] = [
  'estimated_price',
  'actual_price',
  'shipping_cost',
  'refunded_amount',
  'budget',
  'default_budget',
  'share_amount'
];
const DATE_FIELDS: readonly string[] = ['birth_date', 'name_day', 'date', 'ordered_at', 'expected_delivery_at', 'delivered_at'];

export function fieldLabel(field: string): string {
  const key = `field.${field}`;
  return hasKey(key) ? t(key) : field;
}

export function formatFieldValue(field: string, value: unknown): string {
  if (value === null || value === undefined || value === '') return '–';
  if (MONEY_FIELDS.includes(field) && typeof value === 'number') return formatMoney(value, intlLocale());
  if (DATE_FIELDS.includes(field) && typeof value === 'string') return formatDate(value, intlLocale());
  switch (field) {
    case 'status':
      return typeof value === 'string' && isGiftStatus(value) ? statusLabel(value) : eventStatusSafe(value);
    case 'priority':
      return priorityLabel(value as Priority);
    case 'payment_status':
      return paymentLabel(value as PaymentStatus);
    case 'visibility':
      return visibilityLabel(value as Visibility);
    case 'kind':
      return kindLabel(value as EventKind);
    case 'split_mode':
      return value === 'manual' ? t('gift.split.manual') : t('gift.split.equal');
    case 'event_id':
      return store.event.get(String(value))?.name ?? '…';
    case 'season_id':
      return store.season.get(String(value))?.name ?? '…';
    case 'person_id':
      return personName(String(value));
    case 'group_id': {
      const g = store.group.get(String(value));
      return g ? groupLabel(g) : '…';
    }
    case 'recipients':
      if (Array.isArray(value)) {
        return value
          .map((r: { person_id: string; share_amount: number | null }) =>
            r.share_amount === null ? personName(r.person_id) : `${personName(r.person_id)} (${formatMoney(r.share_amount, intlLocale())})`
          )
          .join(', ');
      }
      return '–';
    case 'shared_with':
      return Array.isArray(value) ? t('conflict.nUsers', { n: value.length }) : '–';
  }
  if (typeof value === 'boolean') return value ? t('common.yes') : t('common.no');
  return String(value);
}

const GIFT_STATUS_SET: readonly string[] = ['idea', 'selected', 'ordered', 'shipping', 'delivered', 'wrapped', 'given', 'cancelled', 'returned'];
function isGiftStatus(v: string): v is GiftStatus {
  return GIFT_STATUS_SET.includes(v);
}
function eventStatusSafe(v: unknown): string {
  return v === 'active' || v === 'completed' || v === 'archived' ? eventStatusLabel(v as EventStatus) : String(v);
}

/** Human title of a record for lists of parked operations. */
export function recordTitle(entity: EntityName, id: string): string {
  switch (entity) {
    case 'gift':
      return store.gift.get(id)?.title ?? id;
    case 'person':
      return store.person.get(id)?.name ?? id;
    case 'event':
      return store.event.get(id)?.name ?? id;
    case 'season':
      return store.season.get(id)?.name ?? id;
    case 'group':
      return store.group.get(id)?.name ?? id;
    case 'event_recipient': {
      const r = store.event_recipient.get(id);
      return r ? `${personName(r.person_id)} – ${store.event.get(r.event_id)?.name ?? '…'}` : id;
    }
  }
}
