<script lang="ts">
  import { Pencil, Plus, Trash2 } from '@lucide/svelte';
  import { ApiError, del, patch, post } from '../../lib/api';
  import { auth } from '../../lib/auth.svelte';
  import { t } from '../../lib/i18n/index.svelte';
  import { createModel } from '../../lib/readmodels.svelte';
  import { toast } from '../../lib/toast.svelte';
  import type { Locale, Role, User, UserPublic } from '../../lib/types';
  import { personName, view } from '../../lib/view.svelte';
  import Field from '../Field.svelte';
  import Modal from '../Modal.svelte';
  import SettingsSection from './SettingsSection.svelte';

  const users = createModel<UserPublic[]>(() => '/users');
  const list = $derived(users.data ?? []);

  // create
  let username = $state('');
  let displayName = $state('');
  let password = $state('');
  let role = $state<Role>('member');
  let personId = $state('');
  let locale = $state<Locale>('cs');
  let createError = $state<string | null>(null);
  let createFields = $state<Record<string, string>>({});

  // edit
  let editing = $state<UserPublic | null>(null);
  let editOpen = $state(false);
  let eName = $state('');
  let eRole = $state<Role>('member');
  let ePerson = $state('');
  let eDisabled = $state(false);
  let ePassword = $state('');
  let editError = $state<string | null>(null);

  let deleting = $state<UserPublic | null>(null);
  let deleteOpen = $state(false);

  function message(e: unknown): string {
    return e instanceof ApiError ? (e.status === 409 ? t('users.conflict') : e.message) : t('common.needsOnline');
  }

  async function createUser(e: SubmitEvent) {
    e.preventDefault();
    createError = null;
    createFields = {};
    try {
      await post<User>('/users', {
        username: username.trim(),
        display_name: displayName.trim(),
        password,
        role,
        locale,
        ...(personId ? { person_id: personId } : {})
      });
      username = displayName = password = '';
      personId = '';
      role = 'member';
      toast(t('users.created'), 'success');
      await users.reload();
    } catch (err) {
      createError = message(err);
      if (err instanceof ApiError) createFields = err.fields;
    }
  }

  function openEdit(u: UserPublic) {
    editing = u;
    eName = u.display_name;
    eRole = u.role;
    ePerson = u.person_id ?? '';
    eDisabled = u.disabled;
    ePassword = '';
    editError = null;
    editOpen = true;
  }

  async function saveEdit(e: SubmitEvent) {
    e.preventDefault();
    const u = editing;
    if (!u) return;
    const body: Record<string, unknown> = {};
    if (eName.trim() !== u.display_name) body.display_name = eName.trim();
    if (eRole !== u.role) body.role = eRole;
    if ((ePerson || null) !== u.person_id) body.person_id = ePerson || null;
    if (eDisabled !== u.disabled) body.disabled = eDisabled;
    if (ePassword) body.password = ePassword;
    if (Object.keys(body).length === 0) {
      editOpen = false;
      return;
    }
    try {
      await patch<User>(`/users/${u.id}`, body);
      editOpen = false;
      toast(t('users.saved'), 'success');
      await users.reload();
    } catch (err) {
      editError = message(err);
    }
  }

  async function confirmDelete() {
    const u = deleting;
    if (!u) return;
    try {
      await del(`/users/${u.id}`);
      deleteOpen = false;
      toast(t('users.deleted'), 'success');
      await users.reload();
    } catch (err) {
      deleteOpen = false;
      toast(message(err), 'error');
    }
  }
</script>

<SettingsSection id="users" title={t('users.title')} intro={t('users.intro')} testid="settings-users">
  <div class="overflow-x-auto">
    <table class="table" data-testid="users-table">
      <caption class="sr-only">{t('users.title')}</caption>
      <thead>
        <tr><th scope="col">{t('settings.displayName')}</th><th scope="col">{t('settings.role')}</th><th scope="col">{t('users.linkedPerson')}</th><th scope="col"><span class="sr-only">{t('common.actions')}</span></th></tr>
      </thead>
      <tbody>
        {#each list as u (u.id)}
          <tr data-testid="user-row" data-username={u.username}>
            <th scope="row" class="!whitespace-normal !text-ink !font-medium">{u.display_name} <span class="font-normal text-muted">({u.username})</span>{#if u.disabled} <span class="badge badge-red">{t('users.disabled')}</span>{/if}</th>
            <td>{u.role === 'admin' ? t('settings.roleAdmin') : t('settings.roleMember')}</td>
            <td>{u.person_id ? personName(u.person_id) : '–'}</td>
            <td class="num">
              <button type="button" class="btn btn-sm" onclick={() => openEdit(u)} data-testid="user-edit-{u.username}"><Pencil size={14} aria-hidden="true" />{t('common.edit')}</button>
              {#if u.id !== auth.user?.id}
                <button type="button" class="btn btn-sm btn-ghost btn-icon" aria-label={t('users.delete', { name: u.display_name })} onclick={() => { deleting = u; deleteOpen = true; }}><Trash2 size={15} aria-hidden="true" /></button>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>

  <form class="grid gap-3 border-t border-line pt-4 sm:grid-cols-2" onsubmit={createUser} data-testid="user-create-form">
    <h3 class="text-base font-semibold sm:col-span-2">{t('users.new')}</h3>
    <Field label={t('login.username')} id="nu-username" error={createFields.username}><input id="nu-username" class="input" autocapitalize="none" required pattern={'[a-zA-Z0-9._\\-]{3,32}'} bind:value={username} data-testid="new-user-username" /></Field>
    <Field label={t('settings.displayName')} id="nu-name" error={createFields.display_name}><input id="nu-name" class="input" required bind:value={displayName} data-testid="new-user-name" /></Field>
    <Field label={t('login.password')} id="nu-pw" error={createFields.password} hint={t('setup.passwordHint')}><input id="nu-pw" class="input" type="password" autocomplete="new-password" minlength="10" required bind:value={password} data-testid="new-user-password" /></Field>
    <Field label={t('settings.role')} id="nu-role">
      <select id="nu-role" class="select" bind:value={role} data-testid="new-user-role"><option value="member">{t('settings.roleMember')}</option><option value="admin">{t('settings.roleAdmin')}</option></select>
    </Field>
    <Field label={t('users.linkedPerson')} id="nu-person" hint={t('users.linkHint')}>
      <select id="nu-person" class="select" bind:value={personId} data-testid="new-user-person"><option value="">–</option>{#each view.people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select>
    </Field>
    <Field label={t('settings.language')} id="nu-locale">
      <select id="nu-locale" class="select" bind:value={locale}><option value="cs">Čeština</option><option value="en">English</option></select>
    </Field>
    {#if createError}<p class="field-error sm:col-span-2" role="alert">{createError}</p>{/if}
    <div class="sm:col-span-2"><button type="submit" class="btn btn-primary" data-testid="new-user-submit"><Plus size={17} aria-hidden="true" />{t('users.create')}</button></div>
  </form>
</SettingsSection>

<Modal bind:open={editOpen} title={t('users.edit')} testid="user-edit-dialog">
  {#if editing}
    <form class="space-y-3" onsubmit={saveEdit}>
      <Field label={t('settings.displayName')} id="eu-name"><input id="eu-name" class="input" bind:value={eName} required /></Field>
      <Field label={t('settings.role')} id="eu-role"><select id="eu-role" class="select" bind:value={eRole}><option value="member">{t('settings.roleMember')}</option><option value="admin">{t('settings.roleAdmin')}</option></select></Field>
      <Field label={t('users.linkedPerson')} id="eu-person" hint={t('users.linkHint')}>
        <select id="eu-person" class="select" bind:value={ePerson} data-testid="edit-user-person"><option value="">–</option>{#each view.people as p (p.id)}<option value={p.id}>{p.name}</option>{/each}</select>
      </Field>
      <label class="flex items-center gap-2"><input type="checkbox" class="size-5" bind:checked={eDisabled} />{t('users.disabledLabel')}</label>
      <Field label={t('users.resetPassword')} id="eu-pw" hint={t('users.resetPasswordHint')}><input id="eu-pw" class="input" type="password" autocomplete="new-password" minlength="10" bind:value={ePassword} /></Field>
      {#if editError}<p class="field-error" role="alert">{editError}</p>{/if}
      <div class="flex justify-end gap-2"><button type="button" class="btn" onclick={() => (editOpen = false)}>{t('common.cancel')}</button><button type="submit" class="btn btn-primary" data-testid="edit-user-save">{t('common.save')}</button></div>
    </form>
  {/if}
</Modal>

<Modal bind:open={deleteOpen} title={t('users.deleteTitle')}>
  <p>{t('users.deleteConfirm', { name: deleting?.display_name ?? '' })}</p>
  {#snippet footer()}
    <button type="button" class="btn" onclick={() => (deleteOpen = false)}>{t('common.cancel')}</button>
    <button type="button" class="btn btn-danger" onclick={confirmDelete} data-testid="user-delete-confirm">{t('common.delete')}</button>
  {/snippet}
</Modal>
