// Fetch wrapper for the GiftKeeper REST API (docs/api.md).

import type { ApiErrorBody } from './types';

export type ErrorCode =
  | 'bad_request'
  | 'unauthenticated'
  | 'forbidden'
  | 'csrf'
  | 'not_found'
  | 'version_conflict'
  | 'conflict'
  | 'too_large'
  | 'validation'
  | 'rate_limited'
  | 'server'
  | 'unknown';

export class ApiError extends Error {
  readonly status: number;
  readonly code: ErrorCode;
  readonly fields: Record<string, string>;
  readonly record: unknown;
  readonly retryAfter: number | null;

  constructor(status: number, body: Partial<ApiErrorBody> | null, retryAfter: number | null = null) {
    super(body?.message ?? `HTTP ${status}`);
    this.name = 'ApiError';
    this.status = status;
    this.code = (body?.error as ErrorCode | undefined) ?? (status >= 500 ? 'server' : 'unknown');
    this.fields = body?.fields ?? {};
    this.record = body?.record;
    this.retryAfter = retryAfter;
  }
}

/** The server could not be reached (offline, DNS, timeout, aborted). */
export class NetworkError extends Error {
  constructor(cause?: unknown) {
    super('Network unavailable');
    this.name = 'NetworkError';
    this.cause = cause;
  }
}

export function isNetworkError(e: unknown): e is NetworkError {
  return e instanceof NetworkError;
}

let csrfToken: string | null = null;
let unauthenticatedHandler: (() => void) | null = null;

export function setCsrfToken(token: string | null): void {
  csrfToken = token;
}

export function getCsrfToken(): string | null {
  return csrfToken;
}

/** Called when a request (other than login/setup) gets 401: the session is gone. */
export function onUnauthenticated(handler: (() => void) | null): void {
  unauthenticatedHandler = handler;
}

const UNSAFE: Record<string, true> = { POST: true, PUT: true, PATCH: true, DELETE: true };
const TIMEOUT_MS = 30_000;

export interface RequestOptions {
  /** Do not treat 401 as an expired session (login endpoint). */
  noSessionHandling?: boolean;
  signal?: AbortSignal;
  timeoutMs?: number;
}

async function parseError(res: Response): Promise<ApiError> {
  let body: Partial<ApiErrorBody> | null = null;
  try {
    body = (await res.json()) as Partial<ApiErrorBody>;
  } catch {
    body = null;
  }
  const ra = res.headers.get('Retry-After');
  const retryAfter = ra && /^\d+$/.test(ra) ? Number(ra) : null;
  return new ApiError(res.status, body, retryAfter);
}

async function send(method: string, path: string, init: RequestInit, opts: RequestOptions): Promise<Response> {
  const headers = new Headers(init.headers);
  if (UNSAFE[method] && csrfToken) headers.set('X-CSRF-Token', csrfToken);
  if (!headers.has('Accept')) headers.set('Accept', 'application/json');
  // Manual timeout/abort wiring: AbortSignal.any/timeout are missing in older Safari.
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), opts.timeoutMs ?? TIMEOUT_MS);
  opts.signal?.addEventListener('abort', () => ctrl.abort(), { once: true });
  let res: Response;
  try {
    res = await fetch(`/api${path}`, { ...init, method, headers, credentials: 'same-origin', signal: ctrl.signal });
  } catch (e) {
    throw new NetworkError(e);
  } finally {
    clearTimeout(timer);
  }
  if (!res.ok) {
    const err = await parseError(res);
    if (res.status === 401 && !opts.noSessionHandling) unauthenticatedHandler?.();
    throw err;
  }
  return res;
}

export async function api<T>(method: string, path: string, body?: unknown, opts: RequestOptions = {}): Promise<T> {
  const headers = new Headers();
  let payload: BodyInit | undefined;
  if (body !== undefined) {
    headers.set('Content-Type', 'application/json');
    payload = JSON.stringify(body);
  }
  const res = await send(method, path, { headers, body: payload }, opts);
  if (res.status === 204 || res.status === 205) return undefined as T;
  const text = await res.text();
  return (text === '' ? undefined : JSON.parse(text)) as T;
}

export const get = <T>(path: string, opts?: RequestOptions) => api<T>('GET', path, undefined, opts);
export const post = <T>(path: string, body?: unknown, opts?: RequestOptions) => api<T>('POST', path, body, opts);
export const patch = <T>(path: string, body?: unknown, opts?: RequestOptions) => api<T>('PATCH', path, body, opts);
export const put = <T>(path: string, body?: unknown, opts?: RequestOptions) => api<T>('PUT', path, body, opts);
export const del = <T = void>(path: string, opts?: RequestOptions) => api<T>('DELETE', path, undefined, opts);

/** Multipart upload (photos, restore). The browser sets the multipart boundary. */
export async function upload<T>(path: string, field: string, file: Blob, filename?: string, opts: RequestOptions = {}): Promise<T> {
  const form = new FormData();
  form.append(field, file, filename ?? (file instanceof File ? file.name : 'upload'));
  const res = await send('POST', path, { body: form }, { timeoutMs: 120_000, ...opts });
  return (await res.json()) as T;
}

/** Download a binary/text response as a Blob (CSV export, backup). */
export async function download(path: string, opts: RequestOptions = {}): Promise<{ blob: Blob; filename: string | null }> {
  const res = await send('GET', path, { headers: { Accept: '*/*' } }, { timeoutMs: 300_000, ...opts });
  const cd = res.headers.get('Content-Disposition') ?? '';
  const m = /filename\*?=(?:UTF-8'')?"?([^";]+)"?/i.exec(cd);
  return { blob: await res.blob(), filename: m?.[1] ? decodeURIComponent(m[1]) : null };
}

/** Save a Blob via a temporary object-URL anchor. */
export function saveBlob(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  a.dataset.native = '';
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

export function photoUrl(photoId: string, size: 'thumb' | 'full' = 'thumb'): string {
  return `/api/photos/${photoId}?size=${size}`;
}

/** Human message for validation errors: map of field → code. */
export function fieldErrors(e: unknown): Record<string, string> {
  return e instanceof ApiError ? e.fields : {};
}
