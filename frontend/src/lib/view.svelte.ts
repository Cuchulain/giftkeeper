// Derived, sorted views over the local entity stores, shared by all screens.

import { auth } from './auth.svelte';
import { store } from './data.svelte';
import type { FilterContext } from './filters';
import { t } from './i18n/index.svelte';
import type { EventRecipient, Gift, GiftEvent, Group, Person, Season } from './types';

const collator = new Intl.Collator('cs', { sensitivity: 'base', numeric: true });

class View {
  people: Person[] = $derived.by(() => [...store.person.values()].sort((a, b) => collator.compare(a.name, b.name)));
  activePeople: Person[] = $derived.by(() => this.people.filter((p) => !p.archived));
  groups: Group[] = $derived.by(() => [...store.group.values()].sort((a, b) => a.sort_order - b.sort_order || collator.compare(a.name, b.name)));
  events: GiftEvent[] = $derived.by(() => [...store.event.values()].sort((a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : collator.compare(a.name, b.name))));
  seasons: Season[] = $derived.by(() => [...store.season.values()].sort((a, b) => b.year - a.year || collator.compare(a.name, b.name)));
  gifts: Gift[] = $derived.by(() => [...store.gift.values()]);
  eventRecipients: EventRecipient[] = $derived.by(() => [...store.event_recipient.values()]);

  recipientsByEvent: Map<string, EventRecipient[]> = $derived.by(() => {
    const m = new Map<string, EventRecipient[]>();
    for (const r of this.eventRecipients) {
      const list = m.get(r.event_id);
      if (list) list.push(r);
      else m.set(r.event_id, [r]);
    }
    return m;
  });

  giftsByEvent: Map<string, Gift[]> = $derived.by(() => {
    const m = new Map<string, Gift[]>();
    for (const g of this.gifts) {
      if (!g.event_id) continue;
      const list = m.get(g.event_id);
      if (list) list.push(g);
      else m.set(g.event_id, [g]);
    }
    return m;
  });

  filterContext: FilterContext = $derived({ events: store.event, people: store.person, groups: store.group });

  get myPersonId(): string | null {
    return auth.user?.person_id ?? null;
  }
}

export const view = new View();

export function personName(id: string | null | undefined): string {
  if (!id) return '–';
  return store.person.get(id)?.name ?? '…';
}

export function eventName(id: string | null | undefined): string {
  if (!id) return '–';
  return store.event.get(id)?.name ?? '…';
}

export function groupLabel(g: Group): string {
  switch (g.builtin) {
    case 'family':
      return t('group.family');
    case 'friends':
      return t('group.friends');
    case 'other':
      return t('group.other');
    default:
      return g.name;
  }
}

export function initials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  const first = parts[0]?.[0] ?? '?';
  const last = parts.length > 1 ? (parts[parts.length - 1]?.[0] ?? '') : '';
  return (first + last).toUpperCase();
}

/** Years that appear in events or seasons, descending, always including the current year. */
export function knownYears(currentYear: number): number[] {
  const ys = new Set<number>([currentYear]);
  for (const e of store.event.values()) ys.add(e.year);
  for (const s of store.season.values()) ys.add(s.year);
  return [...ys].sort((a, b) => b - a);
}
