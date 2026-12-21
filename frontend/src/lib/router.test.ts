import { describe, expect, it } from 'vitest';
import { buildQuery, isActivePath, matchPath, safeReturnPath, sectionOf } from './router.svelte';

describe('safeReturnPath', () => {
  it('keeps app paths with their query and hash', () => {
    expect(safeReturnPath('/gifts?status=idea&q=kniha')).toBe('/gifts?status=idea&q=kniha');
    expect(safeReturnPath('/gifts')).toBe('/gifts');
    expect(safeReturnPath('/people/1#x')).toBe('/people/1#x');
  });
  it('rejects anything that could leave the app (open redirect)', () => {
    for (const bad of ['https://evil.example/', '//evil.example', '/\\evil.example', '/\t/evil.example', '/\n/evil.example', 'javascript:alert(1)', 'gifts', '', null, undefined]) {
      expect(safeReturnPath(bad), String(bad)).toBeUndefined();
    }
  });
});

describe('matchPath', () => {
  it('matches static routes', () => {
    expect(matchPath('/')).toEqual({ name: 'dashboard', params: {} });
    expect(matchPath('/gifts')).toEqual({ name: 'gifts', params: {} });
    expect(matchPath('/print/shopping').name).toBe('print_shopping');
    expect(matchPath('/share').name).toBe('share');
  });
  it('prefers static segments over params', () => {
    expect(matchPath('/gifts/new').name).toBe('gift_new');
    expect(matchPath('/gifts/abc').name).toBe('gift');
    expect(matchPath('/gifts/abc/edit')).toEqual({ name: 'gift_edit', params: { id: 'abc' } });
  });
  it('decodes params and ignores trailing slashes', () => {
    expect(matchPath('/people/a%20b/')).toEqual({ name: 'person', params: { id: 'a b' } });
    expect(matchPath('/seasons/1234')).toEqual({ name: 'season', params: { id: '1234' } });
  });
  it('returns not_found for unknown paths and bad escapes', () => {
    expect(matchPath('/nope').name).toBe('not_found');
    expect(matchPath('/gifts/a/b/c').name).toBe('not_found');
    expect(matchPath('/people/%E0%A4%A').name).toBe('not_found');
  });
});

describe('navigation state', () => {
  it('maps routes to nav sections', () => {
    expect(sectionOf('gift_edit')).toBe('gifts');
    expect(sectionOf('season')).toBe('events');
    expect(sectionOf('share')).toBe('ideas');
  });
  it('matches active prefixes at segment boundaries', () => {
    expect(isActivePath('/gifts', '/gifts/abc')).toBe(true);
    expect(isActivePath('/gifts', '/giftsx')).toBe(false);
    expect(isActivePath('/', '/gifts')).toBe(false);
    expect(isActivePath('/', '/')).toBe(true);
  });
  it('builds query strings skipping empty values', () => {
    expect(buildQuery({ a: 'x y', b: '', c: null, d: undefined, e: false, f: 0, g: true })).toBe('?a=x+y&f=0&g=true');
    expect(buildQuery({})).toBe('');
  });
});
