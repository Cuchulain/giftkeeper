import { cs, type MessageKey } from './cs';
import { en } from './en';
import type { Locale } from '../types';

export type { MessageKey };

const dictionaries: Record<Locale, Record<MessageKey, string>> = { cs, en };

const state = $state<{ locale: Locale }>({ locale: detectLocale() });

/**
 * Locale before a user is known (after login the user's own locale applies): the saved choice first,
 * then the browser's preferred languages in order – Czech or Slovak → `cs`, English → `en`. A browser
 * that prefers only other languages gets English; no language information at all keeps the default `cs`.
 */
export function pickLocale(saved: string | null, languages: readonly string[]): Locale {
  if (saved === 'cs' || saved === 'en') return saved;
  for (const tag of languages) {
    const primary = tag.toLowerCase().split('-')[0];
    if (primary === 'cs' || primary === 'sk') return 'cs';
    if (primary === 'en') return 'en';
  }
  return languages.length > 0 ? 'en' : 'cs';
}

function detectLocale(): Locale {
  let saved: string | null = null;
  try {
    saved = localStorage.getItem('gk.locale');
  } catch {
    /* storage unavailable */
  }
  const languages = typeof navigator === 'undefined' ? [] : navigator.languages?.length ? navigator.languages : [navigator.language].filter(Boolean);
  return pickLocale(saved, languages);
}

export function getLocale(): Locale {
  return state.locale;
}

export function setLocale(l: Locale): void {
  state.locale = l;
  try {
    localStorage.setItem('gk.locale', l);
  } catch {
    /* storage unavailable */
  }
  if (typeof document !== 'undefined') document.documentElement.lang = l;
}

/** BCP 47 tag for Intl. */
export function intlLocale(): string {
  return state.locale === 'cs' ? 'cs-CZ' : 'en-GB';
}

export function interpolate(template: string, params?: Record<string, string | number>): string {
  if (!params) return template;
  return template.replace(/\{(\w+)\}/g, (m, k: string) => (k in params ? String(params[k]) : m));
}

/** Translate a typed key; `{name}` placeholders are replaced from `params`. Reactive on locale. */
export function t(key: MessageKey, params?: Record<string, string | number>): string {
  return interpolate(dictionaries[state.locale][key], params);
}

/**
 * Plural form: looks up `<base>.<category>` (`one`, `few`, `many`, `other`), falling back to `other`.
 * `{n}` is always available.
 */
export function tn(base: PluralBase, n: number, params: Record<string, string | number> = {}): string {
  const cat = new Intl.PluralRules(intlLocale()).select(n);
  const dict = dictionaries[state.locale];
  const key = `${base}.${cat}` as MessageKey;
  const fallback = `${base}.other` as MessageKey;
  return interpolate(dict[key] ?? dict[fallback], { n, ...params });
}

type StripSuffix<K extends string> = K extends `${infer B}.${'one' | 'few' | 'many' | 'other'}` ? B : never;
export type PluralBase = StripSuffix<MessageKey>;

export function hasKey(key: string): key is MessageKey {
  return key in cs;
}
