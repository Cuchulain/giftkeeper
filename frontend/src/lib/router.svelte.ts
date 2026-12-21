// Lightweight History API router (no SvelteKit). Pure matching is exported for tests.

export type RouteName =
  | 'dashboard'
  | 'events'
  | 'event'
  | 'seasons'
  | 'season'
  | 'gifts'
  | 'gift_new'
  | 'gift'
  | 'gift_edit'
  | 'people'
  | 'person'
  | 'ideas'
  | 'stats'
  | 'archive'
  | 'settings'
  | 'share'
  | 'print_gifts'
  | 'print_shopping'
  | 'login'
  | 'setup'
  | 'not_found';

interface RouteDef {
  name: RouteName;
  pattern: string;
}

// Order matters: static segments before params.
export const ROUTES: readonly RouteDef[] = [
  { name: 'dashboard', pattern: '/' },
  { name: 'events', pattern: '/events' },
  { name: 'event', pattern: '/events/:id' },
  { name: 'seasons', pattern: '/seasons' },
  { name: 'season', pattern: '/seasons/:id' },
  { name: 'gifts', pattern: '/gifts' },
  { name: 'gift_new', pattern: '/gifts/new' },
  { name: 'gift_edit', pattern: '/gifts/:id/edit' },
  { name: 'gift', pattern: '/gifts/:id' },
  { name: 'people', pattern: '/people' },
  { name: 'person', pattern: '/people/:id' },
  { name: 'ideas', pattern: '/ideas' },
  { name: 'stats', pattern: '/stats' },
  { name: 'archive', pattern: '/archive' },
  { name: 'settings', pattern: '/settings' },
  { name: 'share', pattern: '/share' },
  { name: 'print_gifts', pattern: '/print/gifts' },
  { name: 'print_shopping', pattern: '/print/shopping' },
  { name: 'login', pattern: '/login' },
  { name: 'setup', pattern: '/setup' }
];

export interface Match {
  name: RouteName;
  params: Record<string, string>;
}

function segments(path: string): string[] {
  return path.split('/').filter((s) => s !== '');
}

export function matchPath(path: string): Match {
  const pathSegs = segments(path);
  for (const def of ROUTES) {
    const patSegs = segments(def.pattern);
    if (patSegs.length !== pathSegs.length) continue;
    const params: Record<string, string> = {};
    let ok = true;
    for (let i = 0; i < patSegs.length; i++) {
      const p = patSegs[i] as string;
      const s = pathSegs[i] as string;
      if (p.startsWith(':')) {
        try {
          params[p.slice(1)] = decodeURIComponent(s);
        } catch {
          ok = false;
          break;
        }
      } else if (p !== s) {
        ok = false;
        break;
      }
    }
    if (ok) return { name: def.name, params };
  }
  return { name: 'not_found', params: {} };
}

/** Section a route belongs to (for active navigation state). */
export function sectionOf(name: RouteName): string {
  switch (name) {
    case 'dashboard':
      return 'dashboard';
    case 'events':
    case 'event':
    case 'seasons':
    case 'season':
      return 'events';
    case 'gifts':
    case 'gift':
    case 'gift_new':
    case 'gift_edit':
      return 'gifts';
    case 'people':
    case 'person':
      return 'people';
    case 'ideas':
    case 'share':
      return 'ideas';
    case 'stats':
      return 'stats';
    case 'archive':
      return 'archive';
    case 'settings':
      return 'settings';
    default:
      return name;
  }
}

export function buildQuery(params: Record<string, string | number | boolean | null | undefined>): string {
  const q = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) {
    if (v === null || v === undefined || v === '' || v === false) continue;
    q.set(k, String(v));
  }
  const s = q.toString();
  return s ? `?${s}` : '';
}

export const router = $state({
  path: typeof location === 'undefined' ? '/' : location.pathname,
  search: typeof location === 'undefined' ? '' : location.search,
  /** Bumped on every navigation – lets screens reset scroll/focus. */
  nav: 0
});

export const route = {
  get name(): RouteName {
    return matchPath(router.path).name;
  },
  get params(): Record<string, string> {
    return matchPath(router.path).params;
  },
  get path(): string {
    return router.path;
  },
  get query(): URLSearchParams {
    return new URLSearchParams(router.search);
  }
};

function sync(): void {
  router.path = location.pathname;
  router.search = location.search;
  router.nav++;
}

export function navigate(to: string, opts: { replace?: boolean } = {}): void {
  const url = new URL(to, location.origin);
  if (url.origin !== location.origin) {
    location.assign(to);
    return;
  }
  const target = url.pathname + url.search + url.hash;
  if (target === location.pathname + location.search + location.hash) return;
  if (opts.replace) history.replaceState(null, '', target);
  else history.pushState(null, '', target);
  sync();
}

/** Replace only the query string (filters live in the URL); keeps the history entry. */
export function setQuery(params: Record<string, string | number | boolean | null | undefined>, opts: { push?: boolean } = {}): void {
  const target = location.pathname + buildQuery(params);
  if (target === location.pathname + location.search) return;
  if (opts.push) history.pushState(null, '', target);
  else history.replaceState(null, '', target);
  router.search = location.search;
}

const RETURN_BASE = 'http://return.invalid';

/**
 * Validates a `?return=` target: only same-app paths are accepted, never another origin
 * (`//evil`, `/\evil`, `/<TAB>/evil` and absolute URLs are rejected), so it cannot become an open redirect.
 */
export function safeReturnPath(raw: string | null | undefined): string | undefined {
  if (!raw || !raw.startsWith('/')) return undefined;
  let url: URL;
  try {
    url = new URL(raw, RETURN_BASE);
  } catch {
    return undefined;
  }
  if (url.origin !== RETURN_BASE) return undefined;
  return url.pathname + url.search + url.hash;
}

export function back(fallback = '/'): void {
  if (history.length > 1) history.back();
  else navigate(fallback, { replace: true });
}

let started = false;
/** Installs popstate and same-origin link interception once. Returns a disposer. */
export function startRouter(): () => void {
  if (started) return () => {};
  started = true;
  const onPop = () => sync();
  const onClick = (e: MouseEvent) => {
    if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
    const a = (e.target as Element | null)?.closest?.('a');
    if (!a || a.target && a.target !== '_self' || a.hasAttribute('download') || a.dataset.native !== undefined) return;
    const href = a.getAttribute('href');
    if (!href || href.startsWith('#') || /^[a-z][a-z0-9+.-]*:/i.test(href) && !href.startsWith(location.origin)) return;
    if (href.startsWith('/api/')) return;
    e.preventDefault();
    navigate(href);
  };
  window.addEventListener('popstate', onPop);
  document.addEventListener('click', onClick);
  sync();
  return () => {
    started = false;
    window.removeEventListener('popstate', onPop);
    document.removeEventListener('click', onClick);
  };
}

/** True when `path` equals or is below `prefix` (`/gifts` matches `/gifts/abc`). */
export function isActivePath(prefix: string, path = router.path): boolean {
  if (prefix === '/') return path === '/';
  return path === prefix || path.startsWith(prefix + '/');
}
