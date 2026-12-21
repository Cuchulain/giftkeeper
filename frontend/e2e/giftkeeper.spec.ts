import { expect, request as requestFactory, test, type APIRequestContext, type APIResponse, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import path from 'node:path';

const PASSWORD = 'correct-horse-battery-2026';
const BASE_URL = process.env.E2E_BASE_URL ?? 'http://127.0.0.1:8080';
const SCREENSHOTS = path.resolve(process.cwd(), '../docs/screenshots');

type Json = Record<string, unknown>;

test.describe.configure({ mode: 'serial' });

async function jsonOk<T = Json>(resp: APIResponse, status = 200): Promise<T> {
  expect(resp.status(), await resp.text()).toBe(status);
  return (await resp.json()) as T;
}

async function ensureAdmin(api: APIRequestContext): Promise<string> {
  const setup = await jsonOk<{ needs_setup: boolean }>(await api.get('/api/setup'));
  if (setup.needs_setup) {
    const body = await jsonOk<{ csrf_token: string }>(
      await api.post('/api/setup', {
        data: { username: 'admin', display_name: 'Správce E2E', password: PASSWORD, locale: 'cs' }
      })
    );
    return body.csrf_token;
  }
  const body = await jsonOk<{ csrf_token: string }>(
    await api.post('/api/auth/login', { data: { username: 'admin', password: PASSWORD } })
  );
  return body.csrf_token;
}

async function login(api: APIRequestContext, username: string): Promise<string> {
  const body = await jsonOk<{ csrf_token: string }>(
    await api.post('/api/auth/login', { data: { username, password: PASSWORD } })
  );
  return body.csrf_token;
}

async function post<T = Json>(api: APIRequestContext, csrf: string, url: string, data: Json, status = 201): Promise<T> {
  return jsonOk<T>(await api.post(url, { data, headers: { 'X-CSRF-Token': csrf } }), status);
}

async function patch<T = Json>(api: APIRequestContext, csrf: string, url: string, data: Json): Promise<T> {
  return jsonOk<T>(await api.patch(url, { data, headers: { 'X-CSRF-Token': csrf } }));
}

function idOf(obj: Json): string {
  const id = obj.id;
  expect(typeof id).toBe('string');
  return id as string;
}

async function seed(api: APIRequestContext, csrf: string, suffix: string) {
  const jan = await post(api, csrf, '/api/people', {
    name: `Janinka ${suffix}`,
    nickname: 'Jani',
    default_budget: 250000,
    interests: 'knihy, les, čaj',
    favorite_colors: 'zelená, zlatá'
  });
  const syn = await post(api, csrf, '/api/people', {
    name: `Syn ${suffix}`,
    default_budget: 300000,
    interests: 'stavebnice, věda'
  });
  const janId = idOf(jan);
  const synId = idOf(syn);

  const season = await post(api, csrf, '/api/seasons', { name: `Zima 2026 ${suffix}`, year: 2026, budget: 900000 });
  const seasonId = idOf(season);
  const yule = await post(api, csrf, '/api/events', {
    name: `Yule 2026 ${suffix}`,
    kind: 'yule',
    date: '2026-12-21',
    year: 2026,
    icon: 'sun-snow',
    color: '#b08d3c',
    budget: 400000,
    season_id: seasonId,
    recurring: true
  });
  const christmas = await post(api, csrf, '/api/events', {
    name: `Vánoce 2026 ${suffix}`,
    kind: 'christmas',
    date: '2026-12-24',
    year: 2026,
    icon: 'tree-pine',
    color: '#2f5d50',
    budget: 500000,
    season_id: seasonId,
    recurring: true
  });
  const yuleId = idOf(yule);
  const christmasId = idOf(christmas);

  for (const event_id of [yuleId, christmasId]) {
    await post(api, csrf, '/api/event-recipients', { event_id, person_id: janId, budget: 220000 });
    await post(api, csrf, '/api/event-recipients', { event_id, person_id: synId, budget: 260000 });
  }

  const wrapped = await post(api, csrf, '/api/gifts', {
    title: `Hotový dárek ${suffix}`,
    event_id: yuleId,
    status: 'wrapped',
    actual_price: 100000,
    shipping_cost: 5000,
    payment_status: 'paid',
    store: 'Knihkupectví',
    recipients: [{ person_id: janId, share_amount: null }]
  });
  const shipping = await post(api, csrf, '/api/gifts', {
    title: `Balík na cestě ${suffix}`,
    event_id: christmasId,
    status: 'shipping',
    actual_price: 120000,
    payment_status: 'paid',
    expected_delivery_at: '2026-12-19',
    store: 'Hračkářství',
    recipients: [{ person_id: janId, share_amount: null }]
  });
  await post(api, csrf, '/api/gifts', {
    title: `Společný stan ${suffix}`,
    event_id: christmasId,
    status: 'selected',
    estimated_price: 200000,
    split_mode: 'manual',
    recipients: [
      { person_id: janId, share_amount: 1 },
      { person_id: synId, share_amount: 1 }
    ]
  });
  const moved = await post(api, csrf, '/api/gifts', {
    title: `Přesunutelný dárek ${suffix}`,
    event_id: yuleId,
    status: 'idea',
    estimated_price: 30000,
    recipients: [{ person_id: synId, share_amount: null }]
  });
  await patch(api, csrf, `/api/gifts/${idOf(moved)}`, {
    version: moved.version,
    event_id: christmasId,
    status: 'ordered'
  });

  const hidden = await post(api, csrf, '/api/gifts', {
    title: `TAJNÉ překvapení ${suffix}`,
    event_id: christmasId,
    status: 'ordered',
    actual_price: 99000,
    private_note: 'nesmí se ukázat obdarovanému',
    recipients: [{ person_id: synId, share_amount: null }]
  });
  const synUser = await post(api, csrf, '/api/users', {
    username: `syn_${suffix.toLowerCase().replace(/[^a-z0-9_-]/g, '_')}`.slice(0, 32),
    display_name: `Syn ${suffix}`,
    password: PASSWORD,
    role: 'admin',
    person_id: synId,
    locale: 'cs'
  });

  const dashboard = await jsonOk<Json>(await api.get('/api/dashboard'));
  expect(JSON.stringify(dashboard)).toContain(`Yule 2026 ${suffix}`);
  const overview = await jsonOk<Json>(await api.get(`/api/seasons/${seasonId}/overview`));
  expect(JSON.stringify(overview)).toContain(janId);
  expect(JSON.stringify(overview)).toContain(synId);
  const gifts = await jsonOk<Json[]>(await api.get(`/api/gifts?q=${encodeURIComponent(suffix)}`));
  expect(gifts.length).toBeGreaterThanOrEqual(5);
  expect(gifts.some((g) => g.title === `Přesunutelný dárek ${suffix}` && g.event_id === christmasId)).toBeTruthy();

  return { janId, synId, seasonId, yuleId, christmasId, wrappedId: idOf(wrapped), shippingId: idOf(shipping), hidden, synUser };
}

async function uiLogin(page: Page) {
  await page.goto('/login');
  await page.getByTestId('login-username').fill('admin');
  await page.getByTestId('login-password').fill(PASSWORD);
  await page.getByTestId('login-submit').click();
  await expect(page.getByTestId('quick-add')).toBeVisible({ timeout: 15_000 });
}

test('desktop scenario: data, privacy, offline sync and screenshots', async ({ page, request, playwright }, testInfo) => {
  test.skip(testInfo.project.name !== 'desktop', 'The full end-to-end scenario runs once; mobile has a separate responsive smoke test.');
  mkdirSync(SCREENSHOTS, { recursive: true });
  const csrf = await ensureAdmin(request);
  const suffix = `desktop-${Date.now().toString(36)}`;
  const data = await seed(request, csrf, suffix);

  const synCtx = await requestFactory.newContext({ baseURL: BASE_URL });
  try {
    const synCsrf = await login(synCtx, (data.synUser.username as string));
    const hiddenList = await jsonOk<Json[]>(await synCtx.get(`/api/gifts?q=${encodeURIComponent('TAJNÉ překvapení ' + suffix)}`));
    expect(hiddenList).toEqual([]);
    const hiddenGet = await synCtx.get(`/api/gifts/${idOf(data.hidden)}`);
    expect(hiddenGet.status()).toBe(404);
    const synDashboard = await jsonOk<Json>(await synCtx.get('/api/dashboard'));
    expect(JSON.stringify(synDashboard)).not.toContain(`TAJNÉ překvapení ${suffix}`);
    const synExport = await jsonOk<Json>(await synCtx.get('/api/export/data.json'));
    expect(JSON.stringify(synExport)).not.toContain(`TAJNÉ překvapení ${suffix}`);
    const synPull = await jsonOk<{ cursor: string; gift_ids: string[] }>(await synCtx.get('/api/sync/pull'));
    expect(typeof synPull.cursor).toBe('string');
    expect(synPull.cursor).not.toMatch(/^\d+$/);
    expect(synPull.gift_ids).not.toContain(idOf(data.hidden));

    await patch(request, csrf, `/api/gifts/${idOf(data.hidden)}`, {
      version: data.hidden.version,
      shared_with: [data.synUser.id]
    });
    const revealed = await synCtx.get(`/api/gifts/${idOf(data.hidden)}`);
    expect(revealed.status(), await revealed.text()).toBe(200);

    // A stale/invalid cursor must become a full pull instead of leaking hidden change counts.
    const fullAgain = await jsonOk<{ full: boolean }>(await synCtx.get('/api/sync/pull?since=not-a-valid-cursor'));
    expect(fullAgain.full).toBe(true);

    // CSRF-protected update through the recipient-linked admin still works for their own non-hidden fields.
    await post(synCtx, synCsrf, '/api/sync/push', { ops: [] }, 200);
  } finally {
    await synCtx.dispose();
  }

  await uiLogin(page);
  await page.goto('/');
  // The event also appears in the coverage matrix header once that loads; check the upcoming-events card.
  await expect(page.getByTestId('upcoming-events').getByRole('link', { name: `Yule 2026 ${suffix}` })).toBeVisible({ timeout: 15_000 });
  await expect(page.getByTestId('dashboard-coverage').getByTestId('overview-table')).toBeVisible({ timeout: 15_000 });
  await page.screenshot({ path: path.join(SCREENSHOTS, 'dashboard.png'), fullPage: true });

  await page.goto(`/seasons/${data.seasonId}`);
  await expect(page.getByText(`Janinka ${suffix}`).first()).toBeVisible({ timeout: 15_000 });
  await page.screenshot({ path: path.join(SCREENSHOTS, 'season-overview.png'), fullPage: true });

  await page.goto(`/gifts/${data.wrappedId}`);
  await expect(page.getByTestId('gift-detail-title')).toContainText(`Hotový dárek ${suffix}`);
  await page.screenshot({ path: path.join(SCREENSHOTS, 'gift-detail.png'), fullPage: true });

  await page.goto('/');
  await expect(page.getByTestId('quick-add')).toBeVisible();
  await page.context().setOffline(true);
  await page.getByTestId('quick-add-title').fill(`Offline nápad ${suffix}`);
  await page.getByTestId('quick-add-person').selectOption(data.janId);
  await page.getByTestId('quick-add-event').selectOption(data.yuleId);
  await page.getByTestId('quick-add-price').fill('129,50');
  await page.getByTestId('quick-add-submit').click();
  await page.context().setOffline(false);
  await page.evaluate(() => window.dispatchEvent(new Event('online')));
  await expect
    .poll(async () => {
      const list = await jsonOk<Json[]>(await request.get(`/api/gifts?q=${encodeURIComponent('Offline nápad ' + suffix)}`));
      return list.length;
    }, { timeout: 15_000 })
    .toBe(1);

  const csv = await request.get('/api/export/gifts.csv');
  expect(csv.status(), await csv.text()).toBe(200);
  expect(await csv.text()).toContain('title;status');
  await jsonOk(await request.get('/api/export/data.json'));
});

test('mobile responsive smoke and screenshot', async ({ page, request }, testInfo) => {
  test.skip(testInfo.project.name !== 'mobile', 'Mobile screenshot only runs in the mobile project.');
  mkdirSync(SCREENSHOTS, { recursive: true });
  const csrf = await ensureAdmin(request);
  const suffix = `mobile-${Date.now().toString(36)}`;
  const data = await seed(request, csrf, suffix);
  await uiLogin(page);
  await page.goto(`/seasons/${data.seasonId}`);
  await expect(page.getByText(`Janinka ${suffix}`).first()).toBeVisible({ timeout: 15_000 });
  await page.screenshot({ path: path.join(SCREENSHOTS, 'mobile.png'), fullPage: true });
  await page.goto('/gifts');
  await expect(page.getByTestId('gift-search')).toBeVisible();
});
