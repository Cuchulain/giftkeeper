<script lang="ts">
  import {
    Baby,
    Cake,
    CalendarHeart,
    Flower,
    Gift,
    GraduationCap,
    Heart,
    Leaf,
    Moon,
    PartyPopper,
    Snowflake,
    Sparkles,
    Star,
    Sun,
    SunSnow,
    TreePine
  } from '@lucide/svelte';

  let { name, size = 20, class: cls = '' }: { name: string; size?: number; class?: string } = $props();

  const icons = {
    gift: Gift,
    'sun-snow': SunSnow,
    'tree-pine': TreePine,
    cake: Cake,
    flower: Flower,
    heart: Heart,
    star: Star,
    sparkles: Sparkles,
    snowflake: Snowflake,
    sun: Sun,
    moon: Moon,
    leaf: Leaf,
    'party-popper': PartyPopper,
    baby: Baby,
    'graduation-cap': GraduationCap,
    'calendar-heart': CalendarHeart
  } as const;

  const Component = $derived(name in icons ? icons[name as keyof typeof icons] : Gift);
</script>

<Component {size} class={cls} aria-hidden="true" />
