// Theme: system (prefers-color-scheme) / light / dark, persisted in localStorage.

export type ThemePref = 'system' | 'light' | 'dark';

const KEY = 'gk.theme';

function read(): ThemePref {
  try {
    const v = localStorage.getItem(KEY);
    if (v === 'light' || v === 'dark' || v === 'system') return v;
  } catch {
    /* storage unavailable */
  }
  return 'system';
}

export const theme = $state({ pref: read() });

function effectiveDark(): boolean {
  if (theme.pref === 'dark') return true;
  if (theme.pref === 'light') return false;
  return window.matchMedia('(prefers-color-scheme: dark)').matches;
}

export function applyTheme(): void {
  const root = document.documentElement;
  if (theme.pref === 'system') delete root.dataset.theme;
  else root.dataset.theme = theme.pref;
  const meta = document.querySelector('meta[name="theme-color"]');
  meta?.setAttribute('content', effectiveDark() ? '#16231f' : '#2f5d50');
}

export function setTheme(pref: ThemePref): void {
  theme.pref = pref;
  try {
    localStorage.setItem(KEY, pref);
  } catch {
    /* storage unavailable */
  }
  applyTheme();
}

export function initTheme(): void {
  applyTheme();
  window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', applyTheme);
}
