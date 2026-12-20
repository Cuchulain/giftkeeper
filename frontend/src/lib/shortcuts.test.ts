import { describe, expect, it } from 'vitest';
import { ShortcutMachine, type KeyInfo } from './shortcuts';

const key = (k: string, now = 0, over: Partial<KeyInfo> = {}): KeyInfo => ({
  key: k,
  ctrl: false,
  meta: false,
  alt: false,
  typing: false,
  now,
  ...over
});

describe('ShortcutMachine', () => {
  it('handles single keys', () => {
    const m = new ShortcutMachine();
    expect(m.handle(key('n'))).toEqual({ type: 'navigate', to: '/gifts/new' });
    expect(m.handle(key('/'))).toEqual({ type: 'search' });
    expect(m.handle(key('?'))).toEqual({ type: 'help' });
    expect(m.handle(key('Escape'))).toEqual({ type: 'escape' });
  });
  it('handles g sequences within the timeout', () => {
    const m = new ShortcutMachine();
    expect(m.handle(key('g', 0))).toBeNull();
    expect(m.handle(key('e', 500))).toEqual({ type: 'navigate', to: '/events' });
    expect(m.handle(key('g', 1000))).toBeNull();
    expect(m.handle(key('g', 1200))).toEqual({ type: 'navigate', to: '/gifts' });
    for (const [k, to] of [['d', '/'], ['p', '/people'], ['i', '/ideas'], ['s', '/stats']] as const) {
      m.handle(key('g', 5000));
      expect(m.handle(key(k, 5100))).toEqual({ type: 'navigate', to });
    }
  });
  it('drops the g prefix after the timeout or an unknown key', () => {
    const m = new ShortcutMachine();
    m.handle(key('g', 0));
    expect(m.handle(key('e', 5000))).toBeNull();
    m.handle(key('g', 6000));
    expect(m.handle(key('x', 6100))).toBeNull();
    expect(m.handle(key('e', 6200))).toBeNull();
  });
  it('ignores keys while typing or with modifiers, but Escape always works', () => {
    const m = new ShortcutMachine();
    expect(m.handle(key('n', 0, { typing: true }))).toBeNull();
    expect(m.handle(key('n', 0, { ctrl: true }))).toBeNull();
    expect(m.handle(key('Escape', 0, { typing: true }))).toEqual({ type: 'escape' });
  });
});
