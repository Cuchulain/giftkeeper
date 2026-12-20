<script lang="ts">
  import { LogOut } from '@lucide/svelte';
  import { auth, logout } from '../lib/auth.svelte';
  import { dataState } from '../lib/data.svelte';
  import { t } from '../lib/i18n/index.svelte';
  import { navigate } from '../lib/router.svelte';
  import { ui } from '../lib/ui.svelte';
  import GroupsManager from '../components/GroupsManager.svelte';
  import Modal from '../components/Modal.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import BackupAdmin from '../components/settings/BackupAdmin.svelte';
  import DataSection from '../components/settings/DataSection.svelte';
  import PasswordSection from '../components/settings/PasswordSection.svelte';
  import ProfileSection from '../components/settings/ProfileSection.svelte';
  import SettingsSection from '../components/settings/SettingsSection.svelte';
  import SyncSection from '../components/settings/SyncSection.svelte';
  import UsersAdmin from '../components/settings/UsersAdmin.svelte';
  import YearBudgetsSection from '../components/settings/YearBudgetsSection.svelte';

  let confirmLogout = $state(false);

  async function doLogout() {
    confirmLogout = false;
    await logout();
    navigate('/', { replace: true });
  }
</script>

<PageHeader title={t('nav.settings')} />

<div class="mx-auto grid max-w-4xl gap-5">
  <ProfileSection />
  <PasswordSection />
  <SyncSection />
  <YearBudgetsSection />
  <SettingsSection id="groups" title={t('groups.manage')}><GroupsManager /></SettingsSection>
  <DataSection />
  {#if auth.user?.role === 'admin'}
    <UsersAdmin />
    <BackupAdmin />
  {/if}
  <SettingsSection id="session" title={t('settings.session')}>
    <p class="text-sm text-muted">{t('settings.shortcutsHint')} <button type="button" class="underline" onclick={() => (ui.helpOpen = true)}>{t('shortcuts.title')}</button></p>
    <div>
      <button type="button" class="btn btn-danger" data-testid="logout-button" onclick={() => (confirmLogout = true)}><LogOut size={17} aria-hidden="true" />{t('settings.logout')}</button>
    </div>
  </SettingsSection>
</div>

<Modal bind:open={confirmLogout} title={t('settings.logout')} testid="logout-dialog">
  <p>{t('settings.logoutText')}</p>
  {#if dataState.pending > 0}<p class="mt-2 rounded-xl border border-danger bg-danger-soft p-3 text-sm" role="alert">{t('settings.logoutPending', { n: dataState.pending })}</p>{/if}
  {#snippet footer()}
    <button type="button" class="btn" onclick={() => (confirmLogout = false)}>{t('common.cancel')}</button>
    <button type="button" class="btn btn-danger" onclick={doLogout} data-testid="logout-confirm">{t('settings.logout')}</button>
  {/snippet}
</Modal>
