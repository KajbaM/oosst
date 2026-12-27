import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext, type Locator, type Page } from '@playwright/test';
import { stopStation } from './stationProcess';
import { practiceAppSettings } from './appSettings';

// The shot detail drawer of the Coach view (FR-COACH-007) and the kind
// change of a shot (FR-SES-011). The tests start their own station, so
// their session never changes the shared station session. The tests share
// one simulator session, so they run in series.
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 700;
const base = `http://127.0.0.1:${port}`;
const folder = join(tmpdir(), `oosst-e2e-drawer-${randomUUID()}`);

interface StateShot {
  id: number;
  number: number;
  t_us: number;
  kind: string;
  status: string;
  display_number: number | null;
  score_tenths: number;
  followthrough_complete?: boolean;
}

interface SessionState {
  session_id: string | null;
  status: string;
  elapsed_us: number;
  shots: StateShot[];
  audit?: { action: string; shot_id: number }[];
  summary?: { by_kind: Record<string, { shots: number }> } | null;
}

let station: ChildProcess | null = null;
let page: Page;
let sessionId = '';

test.describe.configure({ mode: 'serial' });

async function json<T>(request: APIRequestContext, path: string): Promise<T> {
  const response = await request.get(`${base}${path}`);
  expect(response.ok(), path).toBe(true);
  return (await response.json()) as T;
}

const session = (request: APIRequestContext) => json<SessionState>(request, '/api/v1/session');

async function action(request: APIRequestContext, name: string, args: object = {}) {
  return request.post(`${base}/api/v1/session/action`, { data: { name, args } });
}

test.beforeAll(async ({ request, browser }) => {
  test.setTimeout(120_000);
  mkdirSync(folder, { recursive: true });
  station = spawn(
    join(process.cwd(), '..', 'target', 'debug', 'oosst-station'),
    ['--no-open', '--port', String(port)],
    {
      env: {
        ...process.env,
        OOSST_PORT: String(port),
        OOSST_HISTORY_PATH: join(folder, 'oosst.db'),
        OOSST_SETTINGS_PATH: join(folder, 'settings.json'),
        OOSST_APP_SETTINGS_PATH: practiceAppSettings(join(folder, 'app.json')),
      },
      stdio: 'ignore',
    },
  );
  await expect
    .poll(async () => (await request.get(`${base}/api/v1/info`).catch(() => null))?.ok() ?? false, {
      timeout: 30_000,
    })
    .toBe(true);
  const created = await request.post(`${base}/api/v1/session`, {
    data: { title: 'Drawer session', target_id: 'issf_10m_air_pistol', input_mode: 'simulator' },
  });
  expect(created.ok()).toBe(true);
  sessionId = ((await created.json()) as { session_id: string }).session_id;
  // Simulator shots pass the aim gate only at some times: ask again until
  // three shots are recorded.
  await expect
    .poll(
      async () => {
        await action(request, 'sim.shot');
        return (await session(request)).shots.length;
      },
      { timeout: 90_000, intervals: [300] },
    )
    .toBeGreaterThanOrEqual(3);
  // The follow-through of the last shot is recorded. Then a pause stops
  // the automatic simulator shots, so the shot numbers stay the same.
  await expect
    .poll(async () => (await session(request)).shots.every((shot) => shot.followthrough_complete), {
      timeout: 10_000,
    })
    .toBe(true);
  expect((await action(request, 'session.pause')).ok()).toBe(true);
  const note = await request.post(`${base}/api/v1/sessions/${sessionId}/annotations`, {
    data: { shot_number: 1, text: 'flinch on release' },
  });
  expect(note.status()).toBe(201);
  page = await browser.newPage();
  await page.setViewportSize({ width: 1440, height: 1000 });
});

test.afterAll(async () => {
  await page?.close();
  await stopStation(station, folder);
  station = null;
});

const drawer = (target: Page) => target.locator('aside.shot-drawer');

/** Opens the Coach view and selects the shot table row of record `number`. */
async function openDrawer(target: Page, number: number): Promise<Locator> {
  await target.goto(`${base}/coach`);
  const row = target.locator(`[data-panel="shots"] tbody tr[data-number="${number}"]`);
  await row.click();
  await expect(row).toHaveAttribute('aria-selected', 'true');
  await expect(drawer(target)).toBeVisible();
  return drawer(target);
}

test('FR-COACH-007 shot drawer shows trace, lanes, metrics and notes', async ({ request, browser }) => {
  test.setTimeout(90_000);
  const panel = await openDrawer(page, 1);
  await expect(panel).toHaveAttribute('aria-label', 'Shot 1 details');
  // The zoomed target with the recorded trace of the shot.
  const canvas = panel.locator('canvas.target-canvas');
  await expect.poll(async () => Number(await canvas.getAttribute('data-trace-points'))).toBeGreaterThan(30);
  // Replay plays the recorded trace again.
  await panel.getByRole('button', { name: 'Replay trace' }).click();
  await expect(panel.getByRole('button', { name: 'Pause replay' })).toBeVisible();
  // The timeline lanes of the shot.
  const lane = panel.getByRole('region', { name: 'Distance from centre graph' });
  await expect.poll(async () => Number(await lane.getAttribute('data-graph-points'))).toBeGreaterThan(30);
  // All metrics of the registry, with values.
  const metrics = panel.getByLabel('All shot metrics').locator('div');
  expect(await metrics.count()).toBeGreaterThan(8);
  const values = await panel.getByLabel('All shot metrics').locator('dd').allTextContents();
  expect(values.filter((value) => value !== '--').length).toBeGreaterThan(3);
  // The notes of the shot.
  await expect(panel.getByRole('list', { name: 'Notes of the shot' })).toContainText('flinch on release');

  // Delete and restore: the drawer follows the shot without a reload.
  const status = panel.locator('[data-field="status"]');
  await expect(status).toHaveText('Valid');
  await panel.getByRole('button', { name: 'Delete shot 1' }).click();
  await expect(status).toHaveText('Deleted');
  expect((await session(request)).shots[0].status).toBe('deleted');
  await panel.getByRole('button', { name: 'Restore shot 1' }).click();
  await expect(status).toHaveText('Valid');
  expect((await session(request)).shots[0].status).toBe('valid');

  // A rescore: the correction of the last shot moves it to the center.
  const last = (await session(request)).shots.at(-1)!;
  await page.locator(`[data-panel="shots"] tbody tr[data-number="${last.number}"]`).click();
  await expect(panel).toHaveAttribute('aria-label', `Shot ${last.display_number} details`);
  await expect(panel.locator('[data-field="score"]')).toHaveText((last.score_tenths / 10).toFixed(1));
  const corrected = await request.post(`${base}/api/v1/session/correct-shot`, {
    data: { x_mm: 0, y_mm: 0, scope: 'from_shot' },
  });
  expect(corrected.ok()).toBe(true);
  await expect(panel.locator('[data-field="score"]')).toHaveText('10.9');
  await expect(panel.locator('[data-field="position"]')).toHaveText('0.00 / 0.00 mm');

  // A viewer sees the drawer, but no write controls.
  const viewerContext = await browser.newContext();
  const viewer = await viewerContext.newPage();
  try {
    await viewer.setViewportSize({ width: 1440, height: 1000 });
    await viewer.routeWebSocket('**/api/v1/ws', (socket) => {
      const server = socket.connectToServer();
      socket.onMessage((message) => server.send(message));
      server.onMessage((message) => {
        const event = JSON.parse(String(message)) as { type: string; data: Record<string, unknown> };
        if (event.type !== 'welcome') return socket.send(message);
        socket.send(JSON.stringify({ ...event, data: { ...event.data, role: 'viewer', permissions: [] } }));
      });
    });
    const viewerPanel = await openDrawer(viewer, 1);
    await expect(viewerPanel.getByRole('list', { name: 'Notes of the shot' })).toContainText('flinch');
    await expect(viewerPanel.getByRole('button', { name: /Delete|Restore/ })).toHaveCount(0);
    await expect(viewerPanel.getByLabel('Shot kind')).toHaveCount(0);
    await expect(viewerPanel.locator('[data-field="kind"]')).toHaveText('Practice');
  } finally {
    await viewerContext.close();
  }
});

test('FR-SES-011 kind change from the drawer', async ({ request }) => {
  test.setTimeout(60_000);
  // During the session: `shot.set_kind` renumbers the shots.
  const panel = await openDrawer(page, 1);
  await panel.getByLabel('Shot kind').selectOption('match');
  await expect
    .poll(async () => (await session(request)).shots.map((shot) => [shot.kind, shot.display_number]))
    .toEqual(expect.arrayContaining([['match', 1]]));
  const live = await session(request);
  expect(live.shots[0]).toMatchObject({ kind: 'match', display_number: 1 });
  expect(live.shots[1]).toMatchObject({ kind: 'practice', display_number: 1 });
  expect(live.audit?.filter((entry) => entry.action === 'change_kind')).toHaveLength(1);
  await expect(panel.getByLabel('Shot kind')).toHaveValue('match');

  // An ended session: the kind changes in History over the stored-session route.
  expect((await action(request, 'session.end')).ok()).toBe(true);
  await page
    .getByRole('dialog', { name: 'End of session summary' })
    .getByRole('button', { name: 'Keep session' })
    .click();
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: /Drawer session/ }).click();
  const row = page.locator('.history-shots tbody tr[data-number="2"]');
  await row.getByRole('button', { name: /^Replay/ }).click();
  const kind = page.locator('.history-target-band').getByLabel('Shot kind');
  await expect(kind).toHaveValue('practice');
  await kind.selectOption('sighter');
  await expect(row).toContainText('S01');
  const stored = await json<{ snapshot: SessionState }>(request, `/api/v1/history/sessions/${sessionId}`);
  expect(stored.snapshot.shots[1]).toMatchObject({ kind: 'sighter', display_number: 1 });
  expect(stored.snapshot.summary?.by_kind.sighter?.shots).toBe(1);
  const audit = await json<{ action: string }[]>(request, `/api/v1/sessions/${sessionId}/audit`);
  expect(audit.filter((entry) => entry.action === 'change_kind')).toHaveLength(2);
});
