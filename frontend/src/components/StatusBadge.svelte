<script lang="ts">
  import {
    Ban,
    Check,
    CircleCheck,
    Gift,
    Lightbulb,
    PackageCheck,
    ShoppingBag,
    Truck,
    Undo2
  } from '@lucide/svelte';
  import { statusLabel, statusTone } from '../lib/labels';
  import type { GiftStatus } from '../lib/types';

  let { status }: { status: GiftStatus } = $props();
  const icons = {
    idea: Lightbulb,
    selected: CircleCheck,
    ordered: ShoppingBag,
    shipping: Truck,
    delivered: PackageCheck,
    wrapped: Gift,
    given: Check,
    cancelled: Ban,
    returned: Undo2
  } as const;
  const Icon = $derived(icons[status]);
  const tone = $derived(statusTone(status));
</script>

<span
  class="badge"
  class:badge-green={tone === 'green'}
  class:badge-gold={tone === 'gold'}
  class:badge-red={tone === 'red'}
  data-status={status}
>
  <Icon size={13} aria-hidden="true" />{statusLabel(status)}
</span>
