import { describe, expect, it } from 'vitest';
import { extractUrl, hostLabel, parseSharedIdea } from './share';

describe('share target', () => {
  it('extracts the first http(s) URL and trims trailing punctuation', () => {
    expect(extractUrl('Koukni na to: https://example.cz/a?b=1, díky')).toBe('https://example.cz/a?b=1');
    expect(extractUrl('(https://example.cz/x).')).toBe('https://example.cz/x');
    expect(extractUrl('žádný odkaz')).toBeNull();
    expect(extractUrl('ftp://example.cz/file')).toBeNull();
    expect(extractUrl(null)).toBeNull();
  });
  it('prefers the url param, then text, then title', () => {
    expect(parseSharedIdea({ url: 'https://a.cz/p', text: 'https://b.cz/q' }).url).toBe('https://a.cz/p');
    expect(parseSharedIdea({ text: 'Hezký svetr https://b.cz/q' })).toEqual({ title: 'Hezký svetr', url: 'https://b.cz/q', description: null });
    expect(parseSharedIdea({ title: 'https://c.cz/' }).url).toBe('https://c.cz/');
  });
  it('uses the title param and keeps remaining text as description', () => {
    expect(parseSharedIdea({ title: 'Kniha', text: 'Skvělá kniha https://shop.cz/k', url: null })).toEqual({
      title: 'Kniha',
      url: 'https://shop.cz/k',
      description: 'Skvělá kniha'
    });
  });
  it('falls back to the hostname when there is no title', () => {
    expect(parseSharedIdea({ url: 'https://www.shop.cz/produkt/1' }).title).toBe('shop.cz');
    expect(hostLabel('nonsense')).toBe('nonsense');
  });
});
