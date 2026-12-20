// Sync engine: push the outbox in order, then pull changes since the cursor (full snapshot without a cursor).
// Local state transitions live in data.svelte.ts; this module owns the network side, triggers and status.

import { ApiError, getCsrfToken, isNetworkError, get, post } from './api';
import {
  applyPull,
  applyPushResults,
  dataState,
  discardOp,
  getMetaValue,
  hasDb,
  markAttempts,
  readOutbox,
  resetCursor,
  resolveParked,
  setChangeHandler,
  setMetaValue
} from './data.svelte';
import type { Op, OutboxEntry, PullResponse, PushResponse } from './types';

export type SyncStatus = 'idle' | 'syncing' | 'offline' | 'error' | 'conflict';

export const syncState = $state({
  status: 'idle' as SyncStatus,
  lastSync: null as number | null,
  error: null as string | null,
  /** Bumped after every successful sync – read-model screens re-fetch when it changes. */
  version: 0
});

/** Ops waiting for a user decision or rejected by the server. */
export const conflicts = {
  get items(): OutboxEntry[] {
    return dataState.parked;
  },
  get count(): number {
    return dataState.parked.length;
  }
};

export const MAX_BATCH = 500;

export function toOp(e: OutboxEntry): Op {
  return {
    op_id: e.op_id,
    entity: e.entity,
    id: e.id,
    action: e.action,
    base_version: e.base_version,
    base: e.base,
    changes: e.changes
  };
}

/** Entries that may be sent: not parked themselves, and not behind a parked op of the same record. */
export function sendable(entries: OutboxEntry[]): OutboxEntry[] {
  const blocked = new Set<string>();
  const out: OutboxEntry[] = [];
  for (const e of entries) {
    const key = `${e.entity}:${e.id}`;
    if (e.conflict || e.rejected) {
      blocked.add(key);
      continue;
    }
    if (!blocked.has(key)) out.push(e);
  }
  return out;
}

async function pushAll(): Promise<void> {
  for (;;) {
    const batch = sendable(await readOutbox()).slice(0, MAX_BATCH);
    if (batch.length === 0) return;
    await markAttempts(batch);
    const resp = await post<PushResponse>('/sync/push', { ops: batch.map(toOp) });
    if (!resp.results || resp.results.length === 0) return;
    await applyPushResults(batch, resp.results);
  }
}

async function pullAll(): Promise<void> {
  const since = await getMetaValue<string>('cursor');
  const resp = await get<PullResponse>(since ? `/sync/pull?since=${encodeURIComponent(since)}` : '/sync/pull');
  await applyPull(resp);
}

let sessionRefresher: (() => Promise<boolean>) | null = null;

/**
 * The auth module registers how to obtain a CSRF token for the live session. Needed after an offline
 * start (cached user, no token) and when the server answers 403 `csrf`.
 */
export function setSessionRefresher(fn: (() => Promise<boolean>) | null): void {
  sessionRefresher = fn;
}

async function ensureSession(): Promise<void> {
  if (!getCsrfToken() && sessionRefresher) await sessionRefresher();
}

let running: Promise<void> | null = null;
let rerun = false;

function errorMessage(e: unknown): string {
  if (e instanceof ApiError) return e.message;
  return e instanceof Error ? e.message : String(e);
}

async function runSync(): Promise<void> {
  syncState.status = 'syncing';
  syncState.error = null;
  try {
    await ensureSession();
    try {
      await pushAll();
    } catch (e) {
      if (!(e instanceof ApiError && e.code === 'csrf' && sessionRefresher && (await sessionRefresher()))) throw e;
      await pushAll();
    }
    await pullAll();
    const now = Date.now();
    syncState.lastSync = now;
    await setMetaValue('last_sync', now);
    syncState.version++;
    syncState.status = dataState.parked.length > 0 ? 'conflict' : 'idle';
  } catch (e) {
    if (isNetworkError(e)) {
      syncState.status = 'offline';
    } else if (e instanceof ApiError && e.status === 401) {
      // The auth module reacts to the 401 (login screen); queued ops stay in the outbox.
      syncState.status = 'error';
      syncState.error = errorMessage(e);
    } else {
      syncState.status = 'error';
      syncState.error = errorMessage(e);
    }
  }
}

/** Run a sync cycle now (coalesces concurrent calls; a call during a run triggers one more cycle). */
export function syncNow(): Promise<void> {
  if (!hasDb()) return Promise.resolve();
  if (running) {
    rerun = true;
    return running;
  }
  const p = (async () => {
    do {
      rerun = false;
      await runSync();
    } while (rerun && hasDb() && syncState.status !== 'offline');
  })().finally(() => {
    running = null;
  });
  running = p;
  return p;
}

/** Resolve a parked conflict op using per-field choices, then sync. */
export async function resolveConflict(entryN: number, choices: Record<string, 'mine' | 'theirs'>): Promise<void> {
  await resolveParked(entryN, choices);
  await syncNow();
}

/** Discard a rejected/parked op, then rebuild local state from the server (full pull). */
export async function discardParked(entryN: number): Promise<void> {
  await discardOp(entryN);
  await resetCursor();
  await syncNow();
}

// ---- triggers -------------------------------------------------------------------------------------
const INTERVAL_MS = 60_000;
const DEBOUNCE_MS = 300;

let stopFn: (() => void) | null = null;
let debounce: number | undefined;

async function registerBackgroundSync(): Promise<void> {
  try {
    if (!('serviceWorker' in navigator)) return;
    const reg = await navigator.serviceWorker.ready;
    const sm = (reg as unknown as { sync?: { register(tag: string): Promise<void> } }).sync;
    await sm?.register('gk-sync');
  } catch {
    /* Background Sync unsupported or denied – foreground triggers still work */
  }
}

/** Start triggers: start, `online`, visibility, 60 s interval while visible, local changes, SW messages. */
export function startSync(): () => void {
  stopFn?.();
  const onOnline = () => void syncNow();
  const onOffline = () => {
    syncState.status = 'offline';
  };
  const onVisibility = () => {
    if (document.visibilityState === 'visible') void syncNow();
  };
  const onMessage = (ev: MessageEvent) => {
    const msg: unknown = ev.data;
    if (typeof msg === 'object' && msg !== null && 'type' in msg && msg.type === 'gk-sync') void syncNow();
  };
  window.addEventListener('online', onOnline);
  window.addEventListener('offline', onOffline);
  document.addEventListener('visibilitychange', onVisibility);
  navigator.serviceWorker?.addEventListener('message', onMessage);
  const timer = setInterval(() => {
    if (document.visibilityState === 'visible') void syncNow();
  }, INTERVAL_MS);
  setChangeHandler(() => {
    clearTimeout(debounce);
    debounce = window.setTimeout(() => void syncNow(), DEBOUNCE_MS);
    void registerBackgroundSync();
  });
  void getMetaValue<number>('last_sync').then((v) => {
    if (v) syncState.lastSync = v;
  });
  void syncNow();
  const stop = () => {
    window.removeEventListener('online', onOnline);
    window.removeEventListener('offline', onOffline);
    document.removeEventListener('visibilitychange', onVisibility);
    navigator.serviceWorker?.removeEventListener('message', onMessage);
    clearInterval(timer);
    clearTimeout(debounce);
    debounce = undefined;
    setChangeHandler(null);
    stopFn = null;
  };
  stopFn = stop;
  return stop;
}

export function stopSync(): void {
  stopFn?.();
  syncState.status = 'idle';
  syncState.lastSync = null;
  syncState.error = null;
}
