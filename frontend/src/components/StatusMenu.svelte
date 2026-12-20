<script lang="ts">
  import { ChevronDown } from '@lucide/svelte';
  import { toast } from '../lib/toast.svelte';
  import { setGiftStatus } from '../lib/giftActions';
  import { t } from '../lib/i18n/index.svelte';
  import { statusLabel } from '../lib/labels';
  import { GIFT_STATUSES, type Gift } from '../lib/types';
  import Menu from './Menu.svelte';
  import StatusBadge from './StatusBadge.svelte';

  let { gift }: { gift: Pick<Gift, 'id' | 'status' | 'title'> } = $props();

  const items = $derived(
    GIFT_STATUSES.map((s) => ({
      id: s,
      label: statusLabel(s),
      checked: gift.status === s,
      onselect: () => {
        void setGiftStatus(gift.id, s).then(() => toast(t('gift.statusChanged', { status: statusLabel(s) }), 'success'));
      }
    }))
  );
</script>

<Menu
  {items}
  label={t('gift.changeStatus', { title: gift.title })}
  testid="status-menu-{gift.id}"
  itemTestid={(id) => `status-option-${id}`}
  class="inline-flex items-center gap-1 rounded-full p-0.5 pr-1.5 hover:bg-surface-2 pointer-coarse:min-h-11"
  align="start"
>
  {#snippet trigger()}
    <StatusBadge status={gift.status} /><ChevronDown size={14} aria-hidden="true" class="text-muted" />
  {/snippet}
</Menu>
