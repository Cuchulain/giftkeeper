// Reactive local data layer. Entities live in IndexedDB (per user) and are mirrored into reactive maps.
// Every write goes through the outbox: local apply (optimistic) + queued op with `op_id`, `base_version`, `base`.
//
// All state transitions run under one async lock so that a sync pull/push result and a user edit
// can never interleave (a pull must not overwrite a record that has a pending op).

import { SvelteMap, SvelteSet } from 'svelte/reactivity';
import { DEFAULTS, jsonEqual, pickWritable, WRITABLE } from './schema';
import { deleteUserDb, getMeta, openUserDb, readAll, setMeta, type GkDB } from './db';
import {
  ENTITY_NAMES,
  type EntityMap,
  type EntityName,
  type FieldConflict,
  type OutboxEntry,
  type PullResponse,
  type OpResult,
  type ApiErrorBody
} from './types';
import { uuid } from './uuid';

type Stores = { [E in EntityName]: SvelteMap<string, EntityMap[E]> };

export const store: Stores = {
  group: new SvelteMap(),
  person: new SvelteMap(),
  season: new SvelteMap(),
  event: new SvelteMap(),
  event_recipient: new SvelteMap(),
  gift: new SvelteMap()
};

export const dataState = $state({
  ready: false,
  userId: null as string | null,
  /** Number of queued ops (including parked ones). */
  pending: 0,
  /** Ops waiting for a user decision (conflict) or that the server rejected. */
  parked: [] as OutboxEntry[]
});

const pendingKeys = new SvelteSet<string>();

let db: GkDB | null = null;
let changeHandler: (() => void) | null = null;

const TX_ENTITIES_OUTBOX = [...ENTITY_NAMES, 'outbox'] as const;
const TX_ENTITIES_OUTBOX_META = [...ENTITY_NAMES, 'outbox', 'meta'] as const;

const recKey = (entity: EntityName, id: string) => `${entity}:${id}`;

export function getDb(): GkDB {
  if (!db) throw new Error('Local database is not open');
  return db;
}

export function hasDb(): boolean {
  return db !== null;
}

/** Called after every local change so the sync engine can push soon. */
export function setChangeHandler(fn: (() => void) | null): void {
  changeHandler = fn;
}

// ---- lock ---------------------------------------------------------------------------------------
let chain: Promise<unknown> = Promise.resolve();
export function withLock<T>(fn: () => Promise<T>): Promise<T> {
  const run = chain.then(fn, fn);
  chain = run.then(
    () => undefined,
    () => undefined
  );
  return run;
}

// ---- lifecycle ----------------------------------------------------------------------------------
export async function openData(userId: string): Promise<void> {
  if (db && dataState.userId === userId) return;
  await closeData();
  const handle = await openUserDb(userId);
  db = handle;
  dataState.userId = userId;
  for (const e of ENTITY_NAMES) {
    const rows = await readAll(handle, e);
    const m = store[e] as SvelteMap<string, EntityMap[typeof e]>;
    m.clear();
    for (const r of rows) m.set(r.id, r);
  }
  await refreshOutbox();
  dataState.ready = true;
}

export async function closeData(): Promise<void> {
  await chain;
  dataState.ready = false;
  if (db) {
    db.close();
    db = null;
  }
  for (const e of ENTITY_NAMES) store[e].clear();
  pendingKeys.clear();
  dataState.pending = 0;
  dataState.parked = [];
  dataState.userId = null;
}

/** Close and delete a user's local database (logout / user switch). */
export async function wipeUserData(userId: string): Promise<void> {
  if (dataState.userId === userId) await closeData();
  await deleteUserDb(userId);
}

export async function refreshOutbox(): Promise<void> {
  const rows = await getDb().getAll('outbox');
  applyOutboxSnapshot(rows);
}

function applyOutboxSnapshot(rows: OutboxEntry[]): void {
  pendingKeys.clear();
  for (const r of rows) pendingKeys.add(recKey(r.entity, r.id));
  dataState.pending = rows.length;
  dataState.parked = rows.filter((r) => r.conflict || r.rejected);
}

/** True while a record has queued local changes (reactive). */
export function isPending(entity: EntityName, id: string): boolean {
  return pendingKeys.has(recKey(entity, id));
}

export async function getMetaValue<T>(key: string): Promise<T | undefined> {
  return getMeta<T>(getDb(), key);
}

export async function setMetaValue(key: string, value: unknown): Promise<void> {
  await setMeta(getDb(), key, value);
}

// ---- local writes -------------------------------------------------------------------------------
const nowIso = () => new Date().toISOString();

export type NewFields<E extends EntityName> = Partial<Omit<EntityMap[E], 'id' | 'version' | 'created_at' | 'updated_at'>> & {
  id?: string;
};

/**
 * Create a record locally and queue a `create` op. Returns the optimistic record.
 * Callers may pass reactive `$state` values; they are snapshotted because IndexedDB's
 * structured clone rejects proxies.
 */
export function create<E extends EntityName>(entity: E, fields: NewFields<E>): Promise<EntityMap[E]> {
  const plain = $state.snapshot(fields) as NewFields<E>;
  return withLock(async () => {
    const handle = getDb();
    const ts = nowIso();
    const rec = {
      ...DEFAULTS[entity],
      ...plain,
      id: plain.id ?? uuid(),
      version: 0,
      created_at: ts,
      updated_at: ts
    } as unknown as EntityMap[E] & Record<string, unknown>;
    if (entity === 'gift') (rec as Record<string, unknown>).owner_id = dataState.userId;
    if ('created_by' in rec && rec.created_by === null) (rec as Record<string, unknown>).created_by = dataState.userId;
    const op: Omit<OutboxEntry, 'n'> = {
      op_id: uuid(),
      entity,
      id: rec.id,
      action: 'create',
      base_version: null,
      base: {},
      changes: pickWritable(entity, rec),
      created_at: Date.now(),
      attempts: 0
    };
    const tx = handle.transaction([entity, 'outbox'], 'readwrite');
    tx.objectStore(entity).put(rec as never);
    tx.objectStore('outbox').add(op as OutboxEntry);
    await tx.done;
    (store[entity] as SvelteMap<string, EntityMap[E]>).set(rec.id, rec);
    await refreshOutbox();
    changeHandler?.();
    return rec;
  });
}

/** Apply `changes` locally and queue an `update` op containing only the fields that really changed. */
export function mutate<E extends EntityName>(entity: E, id: string, changes: Partial<EntityMap[E]>): Promise<void> {
  const plain = $state.snapshot(changes) as Partial<EntityMap[E]>;
  return withLock(async () => {
    const handle = getDb();
    const m = store[entity] as SvelteMap<string, EntityMap[E]>;
    const cur = m.get(id);
    if (!cur) throw new Error(`${entity} ${id} not found locally`);
    const curRec = cur as unknown as Record<string, unknown>;
    const diff: Record<string, unknown> = {};
    const base: Record<string, unknown> = {};
    for (const [field, value] of Object.entries(plain)) {
      if (!(WRITABLE[entity] as readonly string[]).includes(field)) continue;
      if (jsonEqual(curRec[field], value)) continue;
      diff[field] = value;
      base[field] = curRec[field] ?? null;
    }
    if (Object.keys(diff).length === 0) return;
    const next = { ...cur, ...diff, updated_at: nowIso() } as EntityMap[E];
    const op: Omit<OutboxEntry, 'n'> = {
      op_id: uuid(),
      entity,
      id,
      action: 'update',
      base_version: Math.max(cur.version, 1),
      base,
      changes: diff,
      created_at: Date.now(),
      attempts: 0
    };
    const tx = handle.transaction([entity, 'outbox'], 'readwrite');
    tx.objectStore(entity).put(next as never);
    tx.objectStore('outbox').add(op as OutboxEntry);
    await tx.done;
    m.set(id, next);
    await refreshOutbox();
    changeHandler?.();
  });
}

/** Delete locally and queue a `delete` op (or cancel never-sent ops of a record created offline). */
export function remove(entity: EntityName, id: string): Promise<void> {
  return withLock(async () => {
    const handle = getDb();
    const m = store[entity] as SvelteMap<string, unknown>;
    const cur = m.get(id) as { version: number } | undefined;
    const outbox = (await handle.getAll('outbox')).filter((o) => o.entity === entity && o.id === id);
    const unsentCreate = outbox.some((o) => o.action === 'create') && outbox.every((o) => o.attempts === 0);
    const tx = handle.transaction([entity, 'outbox'], 'readwrite');
    tx.objectStore(entity).delete(id);
    if (unsentCreate) {
      for (const o of outbox) tx.objectStore('outbox').delete(o.n as number);
    } else {
      tx.objectStore('outbox').add({
        op_id: uuid(),
        entity,
        id,
        action: 'delete',
        base_version: Math.max(cur?.version ?? 1, 1),
        base: {},
        changes: {},
        created_at: Date.now(),
        attempts: 0
      } as OutboxEntry);
    }
    await tx.done;
    m.delete(id);
    await refreshOutbox();
    changeHandler?.();
  });
}

/** Put a server record (e.g. the response of `POST /events/:id/clone`) into the local store. */
export function applyServerRecord<E extends EntityName>(entity: E, rec: EntityMap[E]): Promise<void> {
  return withLock(async () => {
    const handle = getDb();
    const pending = (await handle.getAll('outbox')).some((o) => o.entity === entity && o.id === rec.id);
    if (pending) return;
    await handle.put(entity, rec as never);
    (store[entity] as SvelteMap<string, EntityMap[E]>).set(rec.id, rec);
  });
}

// ---- sync results ---------------------------------------------------------------------------------

/** Outbox entries in order (sync decides what is sendable). */
export async function readOutbox(): Promise<OutboxEntry[]> {
  return getDb().getAll('outbox');
}

export async function markAttempts(entries: OutboxEntry[]): Promise<void> {
  await withLock(async () => {
    const tx = getDb().transaction('outbox', 'readwrite');
    for (const e of entries) {
      const cur = await tx.store.get(e.n as number);
      if (cur) await tx.store.put({ ...cur, attempts: cur.attempts + 1 });
    }
    await tx.done;
  });
}

/**
 * Apply push results for a sent batch. Applied/duplicate ops leave the outbox and their server record
 * becomes the local record (unless later ops for the same record are still queued – then only
 * the version is taken over and the later ops are rebased onto the new version).
 */
export function applyPushResults(sent: OutboxEntry[], results: OpResult[]): Promise<{ conflicts: number; rejected: number }> {
  return withLock(async () => {
    const handle = getDb();
    const tx = handle.transaction(TX_ENTITIES_OUTBOX, 'readwrite');
    const outbox = await tx.objectStore('outbox').getAll();
    const byOpId = new Map(results.map((r) => [r.op_id, r]));
    const doneNs = new Set(
      sent.filter((e) => {
        const r = byOpId.get(e.op_id);
        return r !== undefined && (r.status === 'applied' || r.status === 'duplicate');
      }).map((e) => e.n as number)
    );
    const memory: (() => void)[] = [];
    let conflicts = 0;
    let rejected = 0;

    for (const entry of sent) {
      const res = byOpId.get(entry.op_id);
      if (!res) continue; // not processed by the server (batch cut) – stays queued
      const n = entry.n as number;
      if (res.status === 'applied' || res.status === 'duplicate') {
        tx.objectStore('outbox').delete(n);
        const stillQueued = outbox.filter((o) => o.entity === entry.entity && o.id === entry.id && !doneNs.has(o.n as number));
        const rec = res.record as (EntityMap[EntityName] & Record<string, unknown>) | undefined;
        const records = store[entry.entity] as SvelteMap<string, unknown>;
        if (entry.action === 'delete') {
          tx.objectStore(entry.entity).delete(entry.id);
          memory.push(() => records.delete(entry.id));
        } else if (rec) {
          if (stillQueued.length === 0) {
            tx.objectStore(entry.entity).put(rec as never);
            memory.push(() => records.set(entry.id, rec));
          } else {
            const local = records.get(entry.id) as Record<string, unknown> | undefined;
            if (local) {
              const merged = { ...local, version: rec.version };
              tx.objectStore(entry.entity).put(merged as never);
              memory.push(() => records.set(entry.id, merged));
            }
            for (const o of stillQueued) {
              if (o.base_version !== null && o.base_version < rec.version) {
                tx.objectStore('outbox').put({ ...o, base_version: rec.version });
              }
            }
          }
        }
      } else if (res.status === 'conflict') {
        conflicts++;
        tx.objectStore('outbox').put({ ...entry, conflict: res.conflicts ?? [], server: res.record, rejected: undefined });
      } else {
        const err: ApiErrorBody = res.error ?? { error: 'rejected', message: 'Rejected by server' };
        if (err.error === 'not_found') {
          // Record vanished or became invisible: nothing to retry. The next pull reconciles local state.
          tx.objectStore('outbox').delete(n);
        } else {
          rejected++;
          tx.objectStore('outbox').put({ ...entry, rejected: err, conflict: undefined });
        }
      }
    }
    await tx.done;
    for (const f of memory) f();
    await refreshOutbox();
    return { conflicts, rejected };
  });
}

/**
 * Apply a pull response. Records with queued ops are never overwritten; the gift manifest removes gifts
 * that are no longer visible (except gifts created offline that are still queued).
 */
export function applyPull(resp: PullResponse): Promise<void> {
  return withLock(async () => {
    const handle = getDb();
    const tx = handle.transaction(TX_ENTITIES_OUTBOX_META, 'readwrite');
    const outbox = await tx.objectStore('outbox').getAll();
    const queued = new Set(outbox.map((o) => recKey(o.entity, o.id)));
    const queuedCreates = new Set(outbox.filter((o) => o.action === 'create').map((o) => recKey(o.entity, o.id)));
    const memory: (() => void)[] = [];

    for (const entity of ENTITY_NAMES) {
      const m = store[entity] as SvelteMap<string, unknown>;
      const incoming = resp.changes[entity] as { id: string }[];
      const os = tx.objectStore(entity);
      for (const rec of incoming) {
        if (queued.has(recKey(entity, rec.id))) continue;
        os.put(rec as never);
        memory.push(() => m.set(rec.id, rec));
      }
      if (entity !== 'gift') {
        const deleted = resp.deleted[entity] ?? [];
        for (const id of deleted) {
          if (queued.has(recKey(entity, id))) continue;
          os.delete(id);
          memory.push(() => m.delete(id));
        }
      }
      if (resp.full && entity !== 'gift') {
        const live = new Set(incoming.map((r) => r.id));
        for (const id of [...m.keys()]) {
          if (!live.has(id) && !queued.has(recKey(entity, id))) {
            os.delete(id);
            memory.push(() => m.delete(id));
          }
        }
      }
    }

    const manifest = new Set(resp.gift_ids);
    const gifts = store.gift as SvelteMap<string, unknown>;
    for (const id of [...gifts.keys()]) {
      if (!manifest.has(id) && !queuedCreates.has(recKey('gift', id))) {
        tx.objectStore('gift').delete(id);
        memory.push(() => gifts.delete(id));
      }
    }

    tx.objectStore('meta').put(resp.cursor, 'cursor');
    await tx.done;
    for (const f of memory) f();
  });
}

/** Conflict resolution: replace a parked entry with a new op built from the user's per-field choices. */
export function resolveParked(entryN: number, choices: Record<string, 'mine' | 'theirs'>): Promise<void> {
  return withLock(async () => {
    const handle = getDb();
    const entry = await handle.get('outbox', entryN);
    if (!entry || !entry.conflict) return;
    const server = (entry.server ?? {}) as Record<string, unknown>;
    const serverVersion = typeof server.version === 'number' ? server.version : (entry.base_version ?? 1);
    const tx = handle.transaction([entry.entity, 'outbox'], 'readwrite');
    const m = store[entry.entity] as SvelteMap<string, unknown>;
    const memory: (() => void)[] = [];

    if (entry.action === 'delete') {
      if (choices.__delete === 'mine') {
        tx.objectStore('outbox').put({
          ...entry,
          op_id: uuid(),
          base_version: serverVersion,
          conflict: undefined,
          server: undefined,
          attempts: 0
        });
      } else {
        // keep the record: drop the delete and restore the server state
        tx.objectStore('outbox').delete(entryN);
        if (Object.keys(server).length > 0) {
          tx.objectStore(entry.entity).put(server as never);
          memory.push(() => m.set(entry.id, server));
        }
      }
    } else {
      const changes: Record<string, unknown> = {};
      const base: Record<string, unknown> = {};
      const conflictFields = new Map<string, FieldConflict>(entry.conflict.map((c) => [c.field, c]));
      const local = { ...((m.get(entry.id) as Record<string, unknown> | undefined) ?? {}) };
      for (const [field, value] of Object.entries(entry.changes)) {
        const c = conflictFields.get(field);
        if (c && choices[field] === 'theirs') {
          local[field] = c.theirs;
          continue;
        }
        changes[field] = value;
        base[field] = server[field] ?? null;
      }
      if (Object.keys(changes).length === 0) tx.objectStore('outbox').delete(entryN);
      else
        tx.objectStore('outbox').put({
          ...entry,
          op_id: uuid(),
          base_version: serverVersion,
          base,
          changes,
          conflict: undefined,
          server: undefined,
          attempts: 0
        });
      local.version = serverVersion;
      if (m.has(entry.id)) {
        tx.objectStore(entry.entity).put(local as never);
        memory.push(() => m.set(entry.id, local));
      }
    }
    await tx.done;
    for (const f of memory) f();
    await refreshOutbox();
    changeHandler?.();
  });
}

/** Drop a parked/rejected op without sending it; the caller should re-pull from scratch afterwards. */
export function discardOp(entryN: number): Promise<void> {
  return withLock(async () => {
    await getDb().delete('outbox', entryN);
    await refreshOutbox();
  });
}

/** Forget the sync cursor: the next pull is a full snapshot applied as a replace. */
export async function resetCursor(): Promise<void> {
  await getDb().delete('meta', 'cursor');
}
