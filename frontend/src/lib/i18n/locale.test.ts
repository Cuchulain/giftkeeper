import { describe, expect, it } from 'vitest';
import { pickLocale } from './index.svelte';

describe('pickLocale', () => {
  it('prefers the saved choice over the browser', () => {
    expect(pickLocale('en', ['cs-CZ'])).toBe('en');
    expect(pickLocale('cs', ['en-US'])).toBe('cs');
  });

  it('follows the first Czech, Slovak or English browser language', () => {
    expect(pickLocale(null, ['cs-CZ', 'en'])).toBe('cs');
    expect(pickLocale(null, ['sk'])).toBe('cs');
    expect(pickLocale(null, ['en-GB', 'cs'])).toBe('en');
    expect(pickLocale(null, ['de-DE', 'cs', 'en'])).toBe('cs');
    expect(pickLocale(null, ['EN-us'])).toBe('en');
  });

  it('falls back to English for other languages and to Czech without any information', () => {
    expect(pickLocale(null, ['de-DE', 'fr'])).toBe('en');
    expect(pickLocale(null, [])).toBe('cs');
    expect(pickLocale('xx', [])).toBe('cs');
  });
});
