import { IDBFactory } from 'fake-indexeddb';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { auth, login, logout } from './auth.svelte';
import { setCsrfToken } from './api';
import {
  applyPull,
  closeData,
  create,
  dataState,
  getMetaValue,
  mutate,
  openData,
  readOutbox,
  remove,
  setMetaValue,
  store,
  wipeUserData
} from './data.svelte';
import { dbName } from './db';
import { conflicts, resolveConflict, stopSync, syncNow, syncState } from './sync.svelte';
import { ENTITY_NAMES, type EntityName, type Op, type OpResult, type PullResponse } from './types';

type Rec = Record<string, unknown> & { id: string; version: number; seq: number };

/** The server never exposes `seq` to clients. */
const pub = <T extends Record<string, unknown> | undefined>(rec: T): T => {
  if (!rec) return rec;
  const { seq: _seq, ...rest } = rec;
  return rest as T;
};

const equal = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Minimal server honouring the push/pull contract of docs/api.md (idempotency, three-way merge). */
class FakeServer {
  seq = 0;
  records = new Map<EntityName, Map<string, Rec>>(ENTITY_NAMES.map((e) => [e, new Map()]));
  deleted = new Map<EntityName, string[]>(ENTITY_NAMES.map((e) => [e, []]));
  processed = new Map<string, OpResult>();
  pushes: Op[][] = [];
  appliedCount = 0;
  failNetwork = 0;
  hiddenGifts = new Set<string>();
  forceConflict = new Set<string>();
  pullSince: (string | null)[] = [];

  put(entity: EntityName, rec: Record<string, unknown> & { id: string }): Rec {
    const prev = this.records.get(entity)?.get(rec.id);
    const next = {
      created_at: '2026-01-01T00:00:00.000Z',
      updated_at: '2026-01-01T00:00:00.000Z',
      ...prev,
      ...rec,
      version: (prev?.version ?? 0) + 1,
      seq: ++this.seq
    } as Rec;
    this.records.get(entity)?.set(rec.id, next);
    return next;
  }

  private applyOp(op: Op): OpResult {
    if (this.forceConflict.has(op.op_id)) {
      return { op_id: op.op_id, status: 'conflict', record: this.records.get(op.entity)?.get(op.id), conflicts: [] };
    }
    const dup = this.processed.get(op.op_id);
    if (dup) return { ...dup, status: 'duplicate' };
    const coll = this.records.get(op.entity) as Map<string, Rec>;
    const cur = coll.get(op.id);
    let result: OpResult;
    if (op.action === 'delete') {
      if (cur) {
        coll.delete(op.id);
        this.deleted.get(op.entity)?.push(op.id);
        this.seq++;
      }
      result = { op_id: op.op_id, status: 'applied' };
    } else if (op.action === 'create' && !cur) {
      result = { op_id: op.op_id, status: 'applied', record: this.put(op.entity, { ...op.changes, id: op.id }) };
    } else if (!cur) {
      result = { op_id: op.op_id, status: 'rejected', error: { error: 'not_found', message: 'nope' } };
    } else {
      const baseVersion = op.action === 'create' ? 1 : op.base_version;
      const conflictsFound = [];
      if (baseVersion !== cur.version) {
        for (const [field, mine] of Object.entries(op.changes)) {
          const base = op.base[field];
          if (!equal(cur[field], base) && !equal(cur[field], mine)) conflictsFound.push({ field, base, mine, theirs: cur[field] });
        }
      }
      result =
        conflictsFound.length > 0
          ? { op_id: op.op_id, status: 'conflict', record: cur, conflicts: conflictsFound }
          : { op_id: op.op_id, status: 'applied', record: this.put(op.entity, { ...cur, ...op.changes, id: op.id }) };
    }
    if (result.status === 'applied') this.appliedCount++;
    this.processed.set(op.op_id, result);
    return result;
  }

  handle(url: string, init?: RequestInit): Response {
    const json = (body: unknown, status = 200) =>
      new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });
    if (this.failNetwork > 0) {
      this.failNetwork--;
      throw new TypeError('Failed to fetch');
    }
    const u = new URL(url, 'http://localhost');
    if (u.pathname === '/api/sync/push') {
      const { ops } = JSON.parse(String(init?.body)) as { ops: Op[] };
      this.pushes.push(ops);
      return json({ results: ops.map((o) => this.applyOp(o)).map((r) => ({ ...r, record: pub(r.record) })) });
    }
    if (u.pathname === '/api/sync/pull') {
      const sinceParam = u.searchParams.get('since');
      this.pullSince.push(sinceParam);
      const m = /^c:(\d+)$/.exec(sinceParam ?? '');
      // Opaque cursor: anything the server cannot decrypt is treated as absent → full snapshot.
      const since = m ? Number(m[1]) : 0;
      const full = !m;
      const changes = Object.fromEntries(
        ENTITY_NAMES.map((e) => [e, [...(this.records.get(e)?.values() ?? [])].filter((r) => r.seq > since && !(e === 'gift' && this.hiddenGifts.has(r.id))).map(pub)])
      ) as unknown as PullResponse['changes'];
      const deleted = Object.fromEntries(
        ENTITY_NAMES.filter((e) => e !== 'gift').map((e) => [e, full ? [] : (this.deleted.get(e) ?? [])])
      ) as unknown as PullResponse['deleted'];
      const gift_ids = [...(this.records.get('gift')?.keys() ?? [])].filter((id) => !this.hiddenGifts.has(id));
      return json({ cursor: `c:${this.seq}`, full, changes, deleted, gift_ids } satisfies PullResponse);
    }
    if (u.pathname === '/api/auth/login') {
      const { username } = JSON.parse(String(init?.body)) as { username: string };
      return json({
        user: { id: username, username, display_name: username, role: 'member', person_id: null, locale: 'cs', disabled: false, created_at: '' },
        csrf_token: 'csrf'
      });
    }
    if (u.pathname === '/api/auth/logout') return new Response(null, { status: 204 });
    return json({ error: 'not_found', message: 'x' }, 404);
  }
}

let server: FakeServer;

beforeEach(async () => {
  // fresh IndexedDB per test
  (globalThis as { indexedDB: IDBFactory }).indexedDB = new IDBFactory();
  server = new FakeServer();
  vi.stubGlobal('fetch', async (url: string, init?: RequestInit) => server.handle(url, init));
  localStorage.clear();
  setCsrfToken('csrf');
  await openData('u1');
});

afterEach(async () => {
  stopSync();
  await closeData();
  vi.unstubAllGlobals();
});

const gift = (title: string) => ({ title, recipients: [], status: 'idea' as const });

describe('outbox', () => {
  it('sends ops in the order they were made, creates before updates', async () => {
    const a = await create('gift', gift('A'));
    const b = await create('gift', gift('B'));
    await mutate('gift', a.id, { title: 'A2' });
    await syncNow();
    expect(server.pushes).toHaveLength(1);
    expect(server.pushes[0]?.map((o) => `${o.action}:${o.id === a.id ? 'A' : 'B'}`)).toEqual(['create:A', 'create:B', 'update:A']);
    expect(await readOutbox()).toHaveLength(0);
    expect(store.gift.get(a.id)?.title).toBe('A2');
    expect(store.gift.get(a.id)?.version).toBe(2);
    expect(store.gift.get(b.id)?.version).toBe(1);
    expect(syncState.status).toBe('idle');
    expect(dataState.pending).toBe(0);
  });

  it('sends only changed fields with their base values', async () => {
    const g = await create('gift', { ...gift('A'), estimated_price: 1000 });
    await syncNow();
    await mutate('gift', g.id, { title: 'A', estimated_price: 2000 });
    const [op] = await readOutbox();
    expect(op).toMatchObject({ action: 'update', base_version: 1, base: { estimated_price: 1000 }, changes: { estimated_price: 2000 } });
  });

  it('retries after a network failure with the same op_id and applies the op once', async () => {
    const g = await create('gift', gift('Offline'));
    const [queued] = await readOutbox();
    server.failNetwork = 1;
    await syncNow();
    expect(syncState.status).toBe('offline');
    expect(await readOutbox()).toHaveLength(1);
    expect(store.gift.get(g.id)?.title).toBe('Offline');

    // The first attempt reached the server but the response was lost: simulate by pre-applying it.
    server.handle('/api/sync/push', { body: JSON.stringify({ ops: [{ ...queued, n: undefined }] }), method: 'POST' });
    await syncNow();
    expect(syncState.status).toBe('idle');
    expect(server.pushes.at(-1)?.[0]?.op_id).toBe(queued?.op_id);
    expect(server.appliedCount).toBe(1);
    expect(server.records.get('gift')?.size).toBe(1);
    expect(await readOutbox()).toHaveLength(0);
    expect(store.gift.get(g.id)?.version).toBe(1);
  });

  it('stores proxied field values such as Svelte $state arrays (structured clone rejects proxies)', async () => {
    const g = await create('gift', { ...gift('Shared'), visibility: 'selected', shared_with: new Proxy(['u2'], {}) });
    await mutate('gift', g.id, { shared_with: new Proxy(['u2', 'u3'], {}) });
    const [created, updated] = await readOutbox();
    expect(created?.changes.shared_with).toEqual(['u2']);
    expect(updated?.changes.shared_with).toEqual(['u2', 'u3']);
    expect(store.gift.get(g.id)?.shared_with).toEqual(['u2', 'u3']);
  });

  it('cancels a record created and deleted offline without ever sending it', async () => {
    const g = await create('gift', gift('Temp'));
    await remove('gift', g.id);
    expect(await readOutbox()).toHaveLength(0);
    await syncNow();
    expect(server.pushes).toHaveLength(0);
    expect(store.gift.size).toBe(0);
  });

  it('queues a delete for synced records and applies it', async () => {
    const g = await create('gift', gift('Bye'));
    await syncNow();
    await remove('gift', g.id);
    const [op] = await readOutbox();
    expect(op).toMatchObject({ action: 'delete', base_version: 1 });
    await syncNow();
    expect(server.records.get('gift')?.has(g.id)).toBe(false);
    expect(store.gift.has(g.id)).toBe(false);
  });
});

describe('pull', () => {
  it('does a full pull at cursor 0 and an incremental pull afterwards', async () => {
    server.put('person', { id: 'p1', name: 'Anna' });
    await syncNow();
    expect(store.person.get('p1')?.name).toBe('Anna');
    server.put('person', { id: 'p2', name: 'Bob' });
    await syncNow();
    expect(server.pushes).toHaveLength(0);
    expect([...store.person.keys()].sort()).toEqual(['p1', 'p2']);
  });

  it('stores the cursor as an opaque string and sends it back verbatim', async () => {
    server.put('person', { id: 'p1', name: 'Anna' });
    await syncNow();
    await syncNow();
    expect(server.pullSince[0]).toBeNull(); // initial pull without `since`
    expect(server.pullSince[1]).toBe('c:1');
    expect(await getMetaValue<string>('cursor')).toBe('c:1');
  });

  it('applies a full snapshot (undecryptable cursor) as a replace, keeping records with pending ops', async () => {
    server.put('person', { id: 'p1', name: 'Anna' });
    server.put('person', { id: 'p2', name: 'Bob' });
    server.put('gift', { id: 'g1', title: 'Synced' });
    await syncNow();
    expect(store.person.size).toBe(2);
    // p2 vanishes on the server without a tombstone; p1 has a local pending edit; a person is created offline
    server.records.get('person')?.delete('p2');
    server.records.get('gift')?.delete('g1');
    await mutate('person', 'p1', { name: 'Anna edited' });
    await setMetaValue('cursor', 'not-decryptable');
    const offlineCreate = await create('person', { name: 'Offline person' });
    // applyPull directly: the sync engine would push the queued ops first
    await applyPull({
      cursor: 'c:7',
      full: true,
      changes: { group: [], person: [], season: [], event: [], event_recipient: [], gift: [] },
      deleted: { group: [], person: [], season: [], event: [], event_recipient: [] },
      gift_ids: []
    });
    expect(store.person.has('p2')).toBe(false);
    expect(store.person.get('p1')?.name).toBe('Anna edited');
    expect(store.person.has(offlineCreate.id)).toBe(true);
    expect(store.gift.has('g1')).toBe(false);
  });

  it('a pull with an unknown cursor makes the server answer full and the client replaces its state', async () => {
    server.put('person', { id: 'p1', name: 'Anna' });
    server.put('person', { id: 'p2', name: 'Bob' });
    await syncNow();
    server.records.get('person')?.delete('p2');
    await setMetaValue('cursor', 'garbage-after-server-restart');
    await syncNow();
    expect(server.pullSince.at(-1)).toBe('garbage-after-server-restart');
    expect([...store.person.keys()]).toEqual(['p1']);
    expect(await getMetaValue<string>('cursor')).toBe(`c:${server.seq}`);
  });

  it('applies tombstones', async () => {
    server.put('person', { id: 'p1', name: 'Anna' });
    await syncNow();
    server.records.get('person')?.delete('p1');
    server.deleted.get('person')?.push('p1');
    server.seq++;
    await syncNow();
    expect(store.person.has('p1')).toBe(false);
  });

  it('never overwrites a record that has a pending op', async () => {
    server.put('person', { id: 'p1', name: 'Anna', notes: null });
    await syncNow();
    await mutate('person', 'p1', { name: 'Mine' });
    server.put('person', { id: 'p1', name: 'Theirs' });
    const resp: PullResponse = {
      cursor: 'c:99',
      full: false,
      changes: { group: [], person: [server.records.get('person')?.get('p1') as never], season: [], event: [], event_recipient: [], gift: [] },
      deleted: { group: [], person: [], season: [], event: [], event_recipient: [] },
      gift_ids: []
    };
    await applyPull(resp);
    expect(store.person.get('p1')?.name).toBe('Mine');
  });

  it('gift manifest removes invisible gifts but keeps gifts created offline', async () => {
    const synced = await create('gift', gift('Synced'));
    await syncNow();
    expect(store.gift.has(synced.id)).toBe(true);
    const offline = await create('gift', gift('Offline'));
    await applyPull({
      cursor: 'c:5',
      full: false,
      changes: { group: [], person: [], season: [], event: [], event_recipient: [], gift: [] },
      deleted: { group: [], person: [], season: [], event: [], event_recipient: [] },
      gift_ids: []
    });
    expect(store.gift.has(synced.id)).toBe(false);
    expect(store.gift.has(offline.id)).toBe(true);
  });

  it('a gift that becomes invisible on the server disappears after sync', async () => {
    server.put('gift', { id: 'g1', title: 'Secret' });
    await syncNow();
    expect(store.gift.has('g1')).toBe(true);
    server.hiddenGifts.add('g1');
    await syncNow();
    expect(store.gift.has('g1')).toBe(false);
  });
});

describe('conflicts', () => {
  async function conflictFixture() {
    server.put('gift', { id: 'g1', title: 'Original', store: 'Shop', estimated_price: 1000 });
    await syncNow();
    // someone else edits title and store on the server
    server.put('gift', { id: 'g1', title: 'Theirs', store: 'Their shop' });
    // we edit the same fields from the stale version
    await mutate('gift', 'g1', { title: 'Mine', store: 'My shop', estimated_price: 2000 });
    await syncNow();
  }

  it('surfaces a conflict and parks the op without applying anything', async () => {
    await conflictFixture();
    expect(syncState.status).toBe('conflict');
    expect(conflicts.count).toBe(1);
    const entry = conflicts.items[0];
    expect(entry?.conflict?.map((c) => c.field).sort()).toEqual(['store', 'title']);
    expect(server.records.get('gift')?.get('g1')?.estimated_price).toBe(1000);
    // the user's local value stays visible and the pull did not overwrite it
    expect(store.gift.get('g1')?.title).toBe('Mine');
  });

  it('resolution builds a new op with server version/base and only the chosen fields', async () => {
    await conflictFixture();
    const entry = conflicts.items[0];
    const oldOpId = entry?.op_id;
    const serverVersion = server.records.get('gift')?.get('g1')?.version;
    server.failNetwork = 1; // keep the new op in the outbox so it can be inspected
    await resolveConflict(entry?.n as number, { title: 'theirs', store: 'mine' });
    const [op] = await readOutbox();
    expect(op?.op_id).not.toBe(oldOpId);
    expect(op?.base_version).toBe(serverVersion);
    expect(op?.changes).toEqual({ store: 'My shop', estimated_price: 2000 });
    expect(op?.base).toEqual({ store: 'Their shop', estimated_price: 1000 });
    expect(op?.conflict).toBeUndefined();
    expect(store.gift.get('g1')?.title).toBe('Theirs');

    await syncNow();
    expect(syncState.status).toBe('idle');
    expect(conflicts.count).toBe(0);
    const final = server.records.get('gift')?.get('g1');
    expect(final).toMatchObject({ title: 'Theirs', store: 'My shop', estimated_price: 2000 });
    expect(store.gift.get('g1')).toMatchObject({ title: 'Theirs', store: 'My shop', version: final?.version });
  });

  it('choosing theirs for every conflicting field drops the op when nothing else changed', async () => {
    server.put('gift', { id: 'g1', title: 'Original' });
    await syncNow();
    server.put('gift', { id: 'g1', title: 'Theirs' });
    await mutate('gift', 'g1', { title: 'Mine' });
    await syncNow();
    expect(conflicts.count).toBe(1);
    await resolveConflict(conflicts.items[0]?.n as number, { title: 'theirs' });
    expect(await readOutbox()).toHaveLength(0);
    expect(store.gift.get('g1')?.title).toBe('Theirs');
    expect(syncState.status).toBe('idle');
  });

  it('keeping mine for a delete conflict resends the delete against the server version', async () => {
    server.put('gift', { id: 'g1', title: 'Original' });
    await syncNow();
    await remove('gift', 'g1');
    // delete conflict with an empty field list, as the contract describes for stale deletes
    const [op] = await readOutbox();
    server.forceConflict.add(op?.op_id as string);
    await syncNow();
    expect(conflicts.count).toBe(1);
    await resolveConflict(conflicts.items[0]?.n as number, { __delete: 'mine' });
    expect(server.records.get('gift')?.has('g1')).toBe(false);
    expect(conflicts.count).toBe(0);
  });
});

describe('per-user databases', () => {
  it('keeps users separate', async () => {
    await create('gift', gift('Of u1'));
    await closeData();
    await openData('u2');
    expect(store.gift.size).toBe(0);
    await create('gift', gift('Of u2'));
    await closeData();
    await openData('u1');
    expect([...store.gift.values()].map((g) => g.title)).toEqual(['Of u1']);
    const names = (await indexedDB.databases()).map((d) => d.name);
    expect(names).toEqual(expect.arrayContaining([dbName('u1'), dbName('u2')]));
  });

  it('wipeUserData deletes the database', async () => {
    await create('gift', gift('x'));
    await wipeUserData('u1');
    const names = (await indexedDB.databases()).map((d) => d.name);
    expect(names).not.toContain(dbName('u1'));
    expect(dataState.ready).toBe(false);
    await openData('u1');
    expect(store.gift.size).toBe(0);
  });

  it('logout wipes the user database and cached read models', async () => {
    await closeData();
    await login('alice', 'secret-password');
    expect(auth.status).toBe('authenticated');
    await create('gift', gift('Private'));
    await logout();
    expect(auth.status).toBe('anonymous');
    const names = (await indexedDB.databases()).map((d) => d.name);
    expect(names).not.toContain(dbName('alice'));
    expect(localStorage.getItem('gk.user')).toBeNull();
  });

  it('switching to another user deletes the previous user database', async () => {
    await closeData();
    await login('alice', 'pw-pw-pw-pw');
    await create('gift', gift('Alice gift'));
    stopSync();
    // session expired without logout, then someone else logs in
    await closeData();
    await login('bob', 'pw-pw-pw-pw');
    const names = (await indexedDB.databases()).map((d) => d.name);
    expect(names).toContain(dbName('bob'));
    expect(names).not.toContain(dbName('alice'));
    expect(store.gift.size).toBe(0);
  });
});
