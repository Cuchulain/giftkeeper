<script module lang="ts">
  export interface MenuItem {
    id: string;
    label: string;
    /** When defined the item is a radio (checked state announced). */
    checked?: boolean;
    danger?: boolean;
    disabled?: boolean;
    onselect: () => void;
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';

  interface Props {
    items: MenuItem[];
    trigger: Snippet;
    label: string;
    testid?: string;
    itemTestid?: (id: string) => string;
    class?: string;
    align?: 'start' | 'end';
  }
  let { items, trigger, label, testid, itemTestid, class: cls = 'btn btn-sm', align = 'end' }: Props = $props();

  let btn: HTMLButtonElement | undefined = $state();
  let pop: HTMLDivElement | undefined = $state();
  let open = $state(false);
  let pos = $state({ top: 0, left: 0 });

  function toggle(e: MouseEvent) {
    e.stopPropagation();
    if (!btn || !pop) return;
    const r = btn.getBoundingClientRect();
    const width = 224;
    const left = align === 'end' ? Math.max(8, Math.min(r.right - width, window.innerWidth - width - 8)) : Math.max(8, Math.min(r.left, window.innerWidth - width - 8));
    const spaceBelow = window.innerHeight - r.bottom;
    const estHeight = items.length * 44 + 16;
    const top = spaceBelow < estHeight && r.top > estHeight ? r.top - estHeight - 4 : r.bottom + 4;
    pos = { top, left };
    pop.togglePopover();
  }

  function onToggle(e: Event) {
    open = (e as ToggleEvent).newState === 'open';
    if (open) {
      queueMicrotask(() => {
        const first = pop?.querySelector<HTMLElement>('[aria-checked="true"]') ?? pop?.querySelector<HTMLElement>('[role^="menuitem"]');
        first?.focus();
      });
    } else {
      btn?.focus({ preventScroll: true });
    }
  }

  function onKey(e: KeyboardEvent) {
    const nodes = [...(pop?.querySelectorAll<HTMLElement>('[role^="menuitem"]:not([disabled])') ?? [])];
    const i = nodes.indexOf(document.activeElement as HTMLElement);
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      nodes[(i + 1) % nodes.length]?.focus();
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      nodes[(i - 1 + nodes.length) % nodes.length]?.focus();
    } else if (e.key === 'Home') {
      e.preventDefault();
      nodes[0]?.focus();
    } else if (e.key === 'End') {
      e.preventDefault();
      nodes[nodes.length - 1]?.focus();
    } else if (e.key === 'Tab') {
      pop?.hidePopover();
    }
  }

  function select(item: MenuItem) {
    pop?.hidePopover();
    item.onselect();
  }
</script>

<button
  bind:this={btn}
  type="button"
  class={cls}
  aria-haspopup="menu"
  aria-expanded={open}
  aria-label={label}
  data-testid={testid}
  onclick={toggle}
>
  {@render trigger()}
</button>
<div
  bind:this={pop}
  popover="auto"
  role="menu"
  tabindex="-1"
  aria-label={label}
  class="menu"
  style="top:{pos.top}px;left:{pos.left}px"
  ontoggle={onToggle}
  onkeydown={onKey}
>
  {#each items as item (item.id)}
    <button
      type="button"
      role={item.checked === undefined ? 'menuitem' : 'menuitemradio'}
      aria-checked={item.checked === undefined ? undefined : item.checked}
      disabled={item.disabled}
      style={item.danger ? 'color: var(--danger)' : ''}
      data-testid={itemTestid?.(item.id)}
      onclick={() => select(item)}
    >
      {item.label}
    </button>
  {/each}
</div>
