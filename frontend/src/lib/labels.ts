import { t, tn } from './i18n/index.svelte';
import type { EventKind, EventStatus, GiftStatus, PaymentStatus, Priority, Visibility } from './types';

export const statusLabel = (s: GiftStatus) => t(`status.${s}`);
export const priorityLabel = (p: Priority) => t(`priority.${p}`);
export const paymentLabel = (p: PaymentStatus) => t(`payment.${p}`);
export const visibilityLabel = (v: Visibility) => t(`visibility.${v}`);
export const kindLabel = (k: EventKind) => t(`kind.${k}`);
export const eventStatusLabel = (s: EventStatus) => t(`eventStatus.${s}`);

/** Tone of a gift status badge. */
export function statusTone(s: GiftStatus): 'neutral' | 'green' | 'gold' | 'red' {
  switch (s) {
    case 'idea':
    case 'selected':
      return 'neutral';
    case 'ordered':
    case 'shipping':
      return 'gold';
    case 'delivered':
    case 'wrapped':
    case 'given':
      return 'green';
    case 'cancelled':
    case 'returned':
      return 'red';
  }
}

/** Next status in the normal flow (for the quick "advance" action). */
export function nextStatus(s: GiftStatus): GiftStatus | null {
  switch (s) {
    case 'idea':
      return 'selected';
    case 'selected':
      return 'ordered';
    case 'ordered':
      return 'shipping';
    case 'shipping':
      return 'delivered';
    case 'delivered':
      return 'wrapped';
    case 'wrapped':
      return 'given';
    default:
      return null;
  }
}

/** "Za 4 dny" / "Dnes" / "Včera" / "Před 3 dny". */
export function countdownLabel(days: number): string {
  if (days === 0) return t('countdown.today');
  if (days === 1) return t('countdown.tomorrow');
  if (days === -1) return t('countdown.yesterday');
  return days > 0 ? tn('countdown.in', days) : tn('countdown.ago', -days);
}
