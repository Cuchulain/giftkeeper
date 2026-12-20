import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

// Warnings that are intentional in this code base:
// - state_referenced_locally: forms copy the initial prop value into editable state (components are re-keyed)
// - class_directive_deprecated / const_tag_deprecated: stable, supported syntax in the pinned Svelte version
const IGNORED = new Set(['state_referenced_locally', 'class_directive_deprecated', 'const_tag_deprecated']);

export default {
  preprocess: vitePreprocess(),
  compilerOptions: { runes: true, warningFilter: (warning) => !IGNORED.has(warning.code) }
};
