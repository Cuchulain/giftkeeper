<script lang="ts">
  import { t } from '../lib/i18n/index.svelte';
  import { ui } from '../lib/ui.svelte';
  import Modal from './Modal.svelte';

  const rows = [
    ['n', 'shortcuts.newGift'],
    ['/', 'shortcuts.search'],
    ['g d', 'shortcuts.goDashboard'],
    ['g e', 'shortcuts.goEvents'],
    ['g g', 'shortcuts.goGifts'],
    ['g p', 'shortcuts.goPeople'],
    ['g i', 'shortcuts.goIdeas'],
    ['g s', 'shortcuts.goStats'],
    ['?', 'shortcuts.help'],
    ['Esc', 'shortcuts.close']
  ] as const;
</script>

<Modal bind:open={ui.helpOpen} title={t('shortcuts.title')} testid="shortcut-help">
  <table class="table">
    <caption class="sr-only">{t('shortcuts.title')}</caption>
    <tbody>
      {#each rows as [keys, text] (keys)}
        <tr>
          <th scope="row" class="w-28">
            {#each keys.split(' ') as k, i (i)}<kbd class="mr-1 rounded-md border border-line bg-surface-2 px-1.5 py-0.5 font-mono text-sm">{k}</kbd>{/each}
          </th>
          <td>{t(text)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
</Modal>
