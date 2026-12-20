// Read-model fetchers (dashboard, overview, stats, …): computed on the server for privacy.
// The last successful response is cached in the user's IndexedDB so screens can be viewed offline.

import { isNetworkError, get } from './api';
import { dataState, getDb, hasDb } from './data.svelte';
import { getCache, setCache } from './db';
import { syncState } from './sync.svelte';

export interface ModelResult<T> {
  data: T;
  /** Served from the offline cache because the server was unreachable. */
  stale: boolean;
  /** Epoch ms when the data was fetched. */
  at: number;
}

export async function fetchModel<T>(path: string): Promise<ModelResult<T>> {
  try {
    const data = await get<T>(path);
    if (hasDb()) await setCache(getDb(), path, data).catch(() => undefined);
    return { data, stale: false, at: Date.now() };
  } catch (e) {
    if (isNetworkError(e) && hasDb()) {
      const cached = await getCache<T>(getDb(), path);
      if (cached) return { data: cached.data, stale: true, at: cached.at };
    }
    throw e;
  }
}

export interface Model<T> {
  readonly data: T | null;
  readonly loading: boolean;
  readonly stale: boolean;
  readonly at: number | null;
  readonly error: Error | null;
  reload(): Promise<void>;
}

/**
 * Reactive read model. Call during component initialisation. `path` may return null to stay idle.
 * Re-fetches when the path changes and after every successful sync.
 */
export function createModel<T>(path: () => string | null): Model<T> {
  let data = $state<T | null>(null);
  let loading = $state(false);
  let stale = $state(false);
  let at = $state<number | null>(null);
  let error = $state<Error | null>(null);
  let seq = 0;

  async function load(p: string | null): Promise<void> {
    if (p === null || !dataState.ready) return;
    const mine = ++seq;
    loading = true;
    try {
      const r = await fetchModel<T>(p);
      if (mine !== seq) return;
      data = r.data;
      stale = r.stale;
      at = r.at;
      error = null;
    } catch (e) {
      if (mine !== seq) return;
      error = e instanceof Error ? e : new Error(String(e));
    } finally {
      if (mine === seq) loading = false;
    }
  }

  $effect(() => {
    const p = path();
    void syncState.version;
    void dataState.ready;
    void load(p);
  });

  return {
    get data() {
      return data;
    },
    get loading() {
      return loading;
    },
    get stale() {
      return stale;
    },
    get at() {
      return at;
    },
    get error() {
      return error;
    },
    reload: () => load(path())
  };
}
