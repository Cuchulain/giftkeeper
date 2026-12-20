import { MediaQuery } from 'svelte/reactivity';

/**
 * Breakpoints as reactive media queries. Layout switches render only one variant (instead of hiding
 * the other with CSS) so that every `data-testid` and landmark exists exactly once.
 */
export const lg = new MediaQuery('min-width: 1024px');
export const md = new MediaQuery('min-width: 768px');
