// Authentication state: me / login / logout / setup. Owns the per-user local database lifecycle:
// on logout and on user switch the previous user's IndexedDB (including the read-model cache) is deleted.

import { ApiError, get, isNetworkError, onUnauthenticated, post, setCsrfToken } from './api';
import { loadCurrency, resetCurrency } from './currency.svelte';
import { closeData, openData, wipeUserData } from './data.svelte';
import { clearRegistry, setRegistry } from './db';
import { setLocale } from './i18n/index.svelte';
import { setSessionRefresher, startSync, stopSync } from './sync.svelte';
import type { Locale, User } from './types';

export type AuthStatus = 'loading' | 'anonymous' | 'authenticated' | 'needs_setup';

export const auth = $state({
  status: 'loading' as AuthStatus,
  user: null as User | null,
  /** Started from the cached user because the server was unreachable. */
  offlineStart: false,
  tokenRequired: false
});

const LAST_USER_KEY = 'gk.user';

interface SessionResponse {
  user: User;
  csrf_token: string;
}

function readLastUser(): User | null {
  try {
    const raw = localStorage.getItem(LAST_USER_KEY);
    return raw ? (JSON.parse(raw) as User) : null;
  } catch {
    return null;
  }
}

function writeLastUser(user: User | null): void {
  try {
    if (user) localStorage.setItem(LAST_USER_KEY, JSON.stringify(user));
    else localStorage.removeItem(LAST_USER_KEY);
  } catch {
    /* storage unavailable */
  }
}

async function startSession(user: User, csrf: string | null): Promise<void> {
  const previous = readLastUser();
  if (previous && previous.id !== user.id) await wipeUserData(previous.id);
  setCsrfToken(csrf);
  writeLastUser(user);
  setLocale(user.locale);
  await openData(user.id);
  void loadCurrency();
  if (csrf) await setRegistry(user.id, csrf).catch(() => undefined);
  auth.user = user;
  auth.status = 'authenticated';
  startSync();
}

async function endSession(wipe: boolean): Promise<void> {
  const user = auth.user ?? readLastUser();
  stopSync();
  await closeData();
  if (wipe && user) await wipeUserData(user.id);
  if (wipe) writeLastUser(null);
  await clearRegistry().catch(() => undefined);
  setCsrfToken(null);
  resetCurrency();
  auth.user = null;
}

/** Determine the initial state: session → setup → login; offline start from the last user. */
export async function initAuth(): Promise<void> {
  setSessionRefresher(refreshSession);
  onUnauthenticated(() => {
    if (auth.status !== 'authenticated') return;
    // Session expired: keep the local DB (queued ops) so the same user can continue after login.
    void endSession(false).then(() => {
      auth.status = 'anonymous';
    });
  });
  try {
    const me = await get<SessionResponse>('/auth/me', { noSessionHandling: true });
    auth.offlineStart = false;
    await startSession(me.user, me.csrf_token);
    return;
  } catch (e) {
    if (isNetworkError(e)) {
      const cached = readLastUser();
      if (cached) {
        auth.offlineStart = true;
        await startSession(cached, null);
      } else {
        auth.status = 'anonymous';
      }
      return;
    }
    if (!(e instanceof ApiError && e.status === 401)) {
      auth.status = 'anonymous';
      return;
    }
  }
  try {
    const s = await get<{ needs_setup: boolean; token_required: boolean }>('/setup', { noSessionHandling: true });
    auth.tokenRequired = s.token_required;
    auth.status = s.needs_setup ? 'needs_setup' : 'anonymous';
  } catch {
    auth.status = 'anonymous';
  }
}

/** After a reconnect while running from the cached user: obtain a CSRF token for the live session. */
export async function refreshSession(): Promise<boolean> {
  try {
    const me = await get<SessionResponse>('/auth/me');
    setCsrfToken(me.csrf_token);
    await setRegistry(me.user.id, me.csrf_token).catch(() => undefined);
    auth.user = me.user;
    writeLastUser(me.user);
    setLocale(me.user.locale);
    auth.offlineStart = false;
    void loadCurrency();
    return true;
  } catch {
    return false;
  }
}

export async function login(username: string, password: string): Promise<void> {
  const res = await post<SessionResponse>('/auth/login', { username, password }, { noSessionHandling: true });
  await startSession(res.user, res.csrf_token);
}

export interface SetupInput {
  username: string;
  display_name: string;
  password: string;
  locale: Locale;
  setup_token?: string;
}

export async function setupAdmin(input: SetupInput): Promise<void> {
  const res = await post<SessionResponse>('/setup', input, { noSessionHandling: true });
  await startSession(res.user, res.csrf_token);
}

export async function logout(): Promise<void> {
  try {
    await post('/auth/logout', undefined, { noSessionHandling: true });
  } catch {
    /* offline: the local data is still wiped; the server session expires on its own */
  }
  await endSession(true);
  auth.status = 'anonymous';
}

/** Apply a changed profile (display name / locale) to the auth state. */
export function updateUser(user: User): void {
  auth.user = user;
  writeLastUser(user);
  setLocale(user.locale);
}
