// IndexedDB layer (idb). One database per user: `giftkeeper-<userId>`.
// Stores: one per syncable entity (keyPath `id`), `outbox` (pending ops, ordered by auto key `n`),
// `meta` (cursor, last sync, …) and `cache` (last read-model responses for offline viewing).

import { deleteDB, openDB, type DBSchema, type IDBPDatabase } from 'idb';
import { ENTITY_NAMES, type EntityMap, type EntityName, type OutboxEntry } from './types';

export interface CacheEntry {
  data: unknown;
  at: number;
}

export interface GkSchema extends DBSchema {
  group: { key: string; value: EntityMap['group'] };
  person: { key: string; value: EntityMap['person'] };
  season: { key: string; value: EntityMap['season'] };
  event: { key: string; value: EntityMap['event'] };
  event_recipient: { key: string; value: EntityMap['event_recipient'] };
  gift: { key: string; value: EntityMap['gift'] };
  outbox: { key: number; value: OutboxEntry };
  meta: { key: string; value: unknown };
  cache: { key: string; value: CacheEntry };
}

export type GkDB = IDBPDatabase<GkSchema>;

export const DB_PREFIX = 'giftkeeper-';
export const DB_VERSION = 1;

export function dbName(userId: string): string {
  return `${DB_PREFIX}${userId}`;
}

export async function openUserDb(userId: string): Promise<GkDB> {
  return openDB<GkSchema>(dbName(userId), DB_VERSION, {
    upgrade(db) {
      for (const name of ENTITY_NAMES) db.createObjectStore(name, { keyPath: 'id' });
      db.createObjectStore('outbox', { keyPath: 'n', autoIncrement: true });
      db.createObjectStore('meta');
      db.createObjectStore('cache');
    }
  });
}

/** Delete a user's database. Any open handle must be closed first (the caller does that). */
export async function deleteUserDb(userId: string): Promise<void> {
  await deleteDB(dbName(userId));
}

/** Delete every GiftKeeper database of this origin (defensive wipe). */
export async function deleteAllUserDbs(): Promise<void> {
  const dbs = (await indexedDB.databases?.()) ?? [];
  await Promise.all(
    dbs.filter((d) => d.name?.startsWith(DB_PREFIX)).map((d) => deleteDB(d.name as string))
  );
}

export async function getMeta<T>(db: GkDB, key: string): Promise<T | undefined> {
  return (await db.get('meta', key)) as T | undefined;
}

export async function setMeta(db: GkDB, key: string, value: unknown): Promise<void> {
  await db.put('meta', value, key);
}

export async function readAll<E extends EntityName>(db: GkDB, entity: E): Promise<EntityMap[E][]> {
  return (await db.getAll(entity)) as EntityMap[E][];
}

export async function getCache<T>(db: GkDB, key: string): Promise<{ data: T; at: number } | undefined> {
  const e = await db.get('cache', key);
  return e ? { data: e.data as T, at: e.at } : undefined;
}

export async function setCache(db: GkDB, key: string, data: unknown): Promise<void> {
  await db.put('cache', { data, at: Date.now() }, key);
}

export async function clearCache(db: GkDB): Promise<void> {
  await db.clear('cache');
}

// ---- session registry for the service worker (Background Sync) --------------------------------------
// The worker cannot read localStorage; it needs the current user id (database name) and CSRF token to
// flush the outbox when the browser fires the `gk-sync` event while no window is open.
const REGISTRY_DB = 'giftkeeper-registry';

export async function setRegistry(userId: string, csrf: string | null): Promise<void> {
  const reg = await openDB(REGISTRY_DB, 1, { upgrade: (d) => void d.createObjectStore('session') });
  try {
    await reg.put('session', { userId, csrf }, 'current');
  } finally {
    reg.close();
  }
}

export async function clearRegistry(): Promise<void> {
  const reg = await openDB(REGISTRY_DB, 1, { upgrade: (d) => void d.createObjectStore('session') });
  try {
    await reg.delete('session', 'current');
  } finally {
    reg.close();
  }
}
