// Keyboard shortcuts: `n` new gift, `/` search, `g` then d/e/g/p/i/s navigation, `?` help, Esc closes panels.

export type ShortcutAction =
  | { type: 'navigate'; to: string }
  | { type: 'search' }
  | { type: 'help' }
  | { type: 'escape' };

export const GO_TARGETS: Record<string, string> = {
  d: '/',
  e: '/events',
  g: '/gifts',
  p: '/people',
  i: '/ideas',
  s: '/stats'
};

export const GO_TIMEOUT_MS = 1500;

export interface KeyInfo {
  key: string;
  ctrl: boolean;
  meta: boolean;
  alt: boolean;
  /** Focus is inside an input, textarea, select or contenteditable element. */
  typing: boolean;
  now: number;
}

/** Pure state machine for the `g` prefix; testable without a DOM. */
export class ShortcutMachine {
  private goAt: number | null = null;

  handle(k: KeyInfo): ShortcutAction | null {
    if (k.key === 'Escape') {
      this.goAt = null;
      return { type: 'escape' };
    }
    if (k.typing || k.ctrl || k.meta || k.alt) {
      this.goAt = null;
      return null;
    }
    if (this.goAt !== null) {
      const fresh = k.now - this.goAt <= GO_TIMEOUT_MS;
      this.goAt = null;
      const target = fresh ? GO_TARGETS[k.key.toLowerCase()] : undefined;
      if (target) return { type: 'navigate', to: target };
      if (fresh && k.key === 'g') {
        // `g g` is a valid sequence handled above (GO_TARGETS.g); anything else falls through
      }
    }
    switch (k.key) {
      case 'n':
        return { type: 'navigate', to: '/gifts/new' };
      case '/':
        return { type: 'search' };
      case '?':
        return { type: 'help' };
      case 'g':
        this.goAt = k.now;
        return null;
      default:
        return null;
    }
  }
}

export function isTypingTarget(el: EventTarget | null): boolean {
  if (!(el instanceof HTMLElement)) return false;
  const tag = el.tagName;
  return tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || el.isContentEditable;
}
