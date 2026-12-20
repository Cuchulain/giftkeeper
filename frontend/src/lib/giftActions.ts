import { mutate, store } from './data.svelte';
import { today } from './dates';
import type { GiftStatus } from './types';

/** Change a gift's status; fills the matching date fields the first time (ordered_at, delivered_at). */
export async function setGiftStatus(giftId: string, status: GiftStatus): Promise<void> {
  const g = store.gift.get(giftId);
  if (!g || g.status === status) return;
  const changes: Partial<NonNullable<typeof g>> = { status };
  if (status === 'ordered' && !g.ordered_at) changes.ordered_at = today();
  if (status === 'delivered' && !g.delivered_at) changes.delivered_at = today();
  await mutate('gift', giftId, changes);
}
