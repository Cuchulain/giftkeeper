<script lang="ts">
  import { photoUrl } from '../lib/api';
  import { initials } from '../lib/view.svelte';
  import type { Person } from '../lib/types';

  let { person, size = 36 }: { person: Pick<Person, 'name' | 'photo_id' | 'avatar_color'>; size?: number } = $props();

  function colorFor(name: string, explicit: string | null): string {
    if (explicit) return explicit;
    let h = 0;
    for (const ch of name) h = (h * 31 + ch.charCodeAt(0)) % 360;
    // Muted palette derived from the name; dark enough for white initials (contrast >= 4.5).
    return `hsl(${h} 32% 32%)`;
  }

  function textColor(bg: string): string {
    const m = /^#([0-9a-f]{6})$/i.exec(bg);
    if (!m) return '#ffffff';
    const n = parseInt(m[1] as string, 16);
    const lin = (c: number) => {
      const v = c / 255;
      return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
    };
    const l = 0.2126 * lin((n >> 16) & 255) + 0.7152 * lin((n >> 8) & 255) + 0.0722 * lin(n & 255);
    return l > 0.35 ? '#1f2a26' : '#ffffff';
  }

  const bg = $derived(colorFor(person.name, person.avatar_color));
</script>

{#if person.photo_id}
  <img
    src={photoUrl(person.photo_id, 'thumb')}
    alt=""
    width={size}
    height={size}
    class="shrink-0 rounded-full object-cover"
    style="width:{size}px;height:{size}px"
    loading="lazy"
  />
{:else}
  <span
    aria-hidden="true"
    class="inline-flex shrink-0 items-center justify-center rounded-full font-semibold select-none"
    style="width:{size}px;height:{size}px;background:{bg};color:{textColor(bg)};font-size:{Math.round(size * 0.38)}px"
  >
    {initials(person.name)}
  </span>
{/if}
