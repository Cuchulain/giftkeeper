<script lang="ts">
  import { Plus } from '@lucide/svelte';
  import { create } from '../lib/data.svelte';
  import { t } from '../lib/i18n/index.svelte';
  import { extractUrl, hostLabel } from '../lib/share';
  import { toast } from '../lib/toast.svelte';
  import { view } from '../lib/view.svelte';
  import Field from './Field.svelte';

  interface Props {
    initial?: { title?: string; url?: string; description?: string };
    onsaved?: () => void;
    heading?: string;
  }
  let { initial = {}, onsaved, heading }: Props = $props();

  let title = $state(initial.title ?? '');
  let url = $state(initial.url ?? '');
  let description = $state(initial.description ?? '');
  let personId = $state('');
  let eventId = $state('');
  let error = $state('');
  let titleInput: HTMLInputElement | undefined = $state();

  function onUrlPaste() {
    const found = extractUrl(url);
    if (found) {
      url = found;
      if (title.trim() === '') title = hostLabel(found);
    }
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    const cleanUrl = url.trim() === '' ? null : extractUrl(url);
    if (url.trim() !== '' && !cleanUrl) {
      error = t('error.field.invalid');
      return;
    }
    const finalTitle = title.trim() || (cleanUrl ? hostLabel(cleanUrl) : '');
    if (!finalTitle) {
      error = t('error.field.required');
      titleInput?.focus();
      return;
    }
    error = '';
    await create('gift', {
      title: finalTitle,
      url: cleanUrl,
      description: description.trim() === '' ? null : description.trim(),
      status: 'idea',
      event_id: eventId || null,
      recipients: personId ? [{ person_id: personId, share_amount: null }] : []
    });
    toast(t('ideas.added'), 'success');
    title = '';
    url = '';
    description = '';
    titleInput?.focus();
    onsaved?.();
  }
</script>

<form class="card card-pad space-y-3" onsubmit={submit} novalidate aria-labelledby="idea-h" data-testid="idea-form">
  <h2 id="idea-h" class="text-lg font-semibold">{heading ?? t('ideas.quickAdd')}</h2>
  <div class="grid gap-3 md:grid-cols-2">
    <Field label={t('field.title')} id="idea-title"><input id="idea-title" class="input" bind:this={titleInput} bind:value={title} maxlength="200" data-testid="idea-title" /></Field>
    <Field label={t('field.url')} id="idea-url" hint={t('ideas.urlHint')}>
      <input id="idea-url" class="input" inputmode="url" bind:value={url} onpaste={() => setTimeout(onUrlPaste, 0)} onblur={onUrlPaste} data-testid="idea-url" />
    </Field>
    <Field label={t('gift.recipient')} id="idea-person">
      <select id="idea-person" class="select" bind:value={personId} data-testid="idea-person">
        <option value="">{t('ideas.unassigned')}</option>
        {#each view.activePeople as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
      </select>
    </Field>
    <Field label={t('field.event_id')} id="idea-event">
      <select id="idea-event" class="select" bind:value={eventId} data-testid="idea-event">
        <option value="">{t('gift.noEvent')}</option>
        {#each view.events.filter((e) => e.status === 'active') as ev (ev.id)}<option value={ev.id}>{ev.name} ({ev.year})</option>{/each}
      </select>
    </Field>
  </div>
  {#if initial.description !== undefined || description}
    <Field label={t('field.description')} id="idea-desc"><textarea id="idea-desc" class="textarea" maxlength="10000" bind:value={description}></textarea></Field>
  {/if}
  {#if error}<p class="field-error" role="alert">{error}</p>{/if}
  <button type="submit" class="btn btn-primary" data-testid="idea-submit"><Plus size={18} aria-hidden="true" />{t('ideas.add')}</button>
</form>
