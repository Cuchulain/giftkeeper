import { cs, type MessageKey } from './cs';
import { en } from './en';
import type { Locale } from '../types';

export type { MessageKey };

const dictionaries: Record<Locale, Record<MessageKey, string>> = { cs, en };

const state = $state<{ locale: Locale }>({ locale: detectLocale() });

function detectLocale(): Locale {
  try {
    const saved = localStorage.getItem('gk.locale');
    if (saved === 'cs' || saved === 'en') return saved;
  } catch {
    /* storage unavailable */
  }
  return 'cs';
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
