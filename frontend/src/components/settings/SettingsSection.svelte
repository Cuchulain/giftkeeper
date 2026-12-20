<script lang="ts">
  import type { Snippet } from 'svelte';
  let { id, title, intro, children, testid }: { id: string; title: string; intro?: string; children: Snippet; testid?: string } = $props();
</script>

<section class="card card-pad space-y-3" aria-labelledby="set-{id}" data-testid={testid ?? `settings-${id}`}>
  <h2 id="set-{id}" class="text-lg font-semibold">{title}</h2>
  {#if intro}<p class="text-sm text-muted">{intro}</p>{/if}
  {@render children()}
</section>
