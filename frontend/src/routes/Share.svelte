<script lang="ts">
  import { navigate, route } from '../lib/router.svelte';
  import { t } from '../lib/i18n/index.svelte';
  import { parseSharedIdea } from '../lib/share';
  import IdeaForm from '../components/IdeaForm.svelte';
  import PageHeader from '../components/PageHeader.svelte';

  const q = route.query;
  const shared = parseSharedIdea({ title: q.get('title'), text: q.get('text'), url: q.get('url') });
  const hasShared = shared.title !== '' || shared.url !== null;
</script>

<div class="mx-auto max-w-2xl">
  <PageHeader title={t('share.title')} subtitle={hasShared ? t('share.received') : t('share.manual')} />
  <IdeaForm
    heading={t('share.formTitle')}
    initial={{ title: shared.title, url: shared.url ?? '', description: shared.description ?? '' }}
    onsaved={() => navigate('/ideas')}
  />
</div>
