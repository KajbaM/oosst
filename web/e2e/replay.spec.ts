import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { stopStation } from './stationProcess';
import { practiceAppSettings } from './appSettings';

// Replay session selection (FR-REP-001, docs/13 §6). The tests start their
// own station, so a session of another test cannot change the running
// session. The lock test uses real sessions; the scope filter test serves
// a fixed session list.
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 1000;
const base = `http://127.0.0.1:${port}`;
const folder = join(tmpdir(), `oosst-e2e-replay-${randomUUID()}`);

let station: ChildProcess | null = null;

test.describe.configure({ mode: 'serial' });

test.beforeAll(async ({ request }) => {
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
});

test.afterAll(async () => {
  await stopStation(station, folder);
  station = null;
});

async function createSession(request: APIRequestContext, title: string) {
  const created = await request.post(`${base}/api/v1/session`, {
    data: {
      title,
      target_id: 'issf_10m_air_pistol',
      input_mode: 'simulator',
      discipline_id: '10m_air_pistol',
    },
  });
  expect(created.ok(), await created.text()).toBe(true);
}

async function endSession(request: APIRequestContext) {
  const ended = await request.post(`${base}/api/v1/session/action`, { data: { name: 'session.end' } });
  expect(ended.ok(), await ended.text()).toBe(true);
}

const heading = (page: Page, title: string) =>
  page.getByRole('region', { name: 'Session analysis' }).getByRole('heading', { name: title, exact: true });

test('FR-REP-001 Replay locks to the running session and Browse picks another session @viewing', async ({
  page,
  request,
}) => {
  await createSession(request, 'Replay ended session');
  await endSession(request);
  await createSession(request, 'Replay running session');

  await page.goto(`${base}/`);
  await expect(page.getByText('RUNNING', { exact: true })).toBeVisible();
  await page.getByRole('tab', { name: 'History' }).click();
  const library = page.getByRole('complementary', { name: 'Saved sessions' });
  const browse = library.getByRole('switch', { name: 'Browse other sessions' });
  await expect(heading(page, 'Replay running session')).toBeVisible();
  await expect(library).toContainText('Locked to the running session');
  await expect(browse).not.toBeChecked();

  // The Browse switch unlocks the view; the running session keeps running.
  await browse.check();
  await expect(library).not.toContainText('Locked to the running session');
  await library.getByRole('button', { name: /Replay ended session/ }).click();
  await expect(heading(page, 'Replay ended session')).toBeVisible();
  const live = (await (await request.get(`${base}/api/v1/session`)).json()) as {
    status: string;
    title: string;
  };
  expect(live).toMatchObject({ status: 'running', title: 'Replay running session' });

  // Browse off returns to the running session.
  await browse.uncheck();
  await expect(heading(page, 'Replay running session')).toBeVisible();
  await expect(library).toContainText('Locked to the running session');

  // A click on another session while locked also turns Browse on.
  await library.getByRole('button', { name: /Replay ended session/ }).click();
  await expect(heading(page, 'Replay ended session')).toBeVisible();
  await expect(browse).toBeChecked();

  // Without a running session there is no lock.
  await endSession(request);
  await expect(browse).toHaveCount(0);
  // The user picked another session, so a new session keeps Browse on.
  await createSession(request, 'Replay next session');
  await expect(browse).toBeChecked();
  await expect(heading(page, 'Replay ended session')).toBeVisible();
  await browse.uncheck();
  await expect(heading(page, 'Replay next session')).toBeVisible();
  await endSession(request);

  // Without a pick, a new running session locks the view.
  await createSession(request, 'Replay last session');
  await expect(heading(page, 'Replay last session')).toBeVisible();
  await expect(browse).not.toBeChecked();
  await endSession(request);
});

const analysis = {
  r50_mm: null,
  sd_x_mm: null,
  sd_y_mm: null,
  sd_radial_mm: null,
  score_sd_tenths: null,
  shots: 0,
  total_int: 0,
  total_tenths: 0,
  average_tenths: null,
  inner_tens: 0,
  mpi_x_mm: null,
  mpi_y_mm: null,
  extreme_spread_mm: null,
  mean_radius_mm: null,
  series_tenths: [],
};

/** Four stored sessions with different disciplines, modes and dates. */
const fixtures = [
  ['Scope pistol free', '10m_air_pistol', 'free_training', 'Free training', '2026-11-01T12:00:00Z'],
  [
    'Scope pistol match',
    '10m_air_pistol',
    'issf_10m_ap_qualification',
    'ISSF 10 m AP qualification',
    '2026-11-05T12:00:00Z',
  ],
  ['Scope rifle free', '10m_air_rifle', 'free_training', 'Free training', '2026-11-10T12:00:00Z'],
  ['Scope old session', null, null, null, '2026-10-20T12:00:00Z'],
] as const;

async function mockSessions(page: Page) {
  const target = (await (
    await page.request.get(`${base}/api/v1/targets/issf_10m_air_pistol`)
  ).json()) as unknown;
  await page.route(/\/api\/v1\/history\/sessions/, (route) => {
    const path = new URL(route.request().url()).pathname;
    if (path.endsWith('/history/sessions'))
      return route.fulfill({
        json: [...fixtures].reverse().map(([title, discipline, preset, presetName, started], index) => ({
          id: `scope-${index}`,
          title,
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
          status: 'ended',
          elapsed_us: 1_000_000,
          started_utc: started,
          updated_utc: started,
          analysis,
          discipline_id: discipline,
          preset_id: preset,
          preset_name: presetName,
        })),
      });
    if (path.endsWith('/metrics'))
      return route.fulfill({ json: { control_ms: 1000, definitions: [], rows: [] } });
    return route.fulfill({
      json: {
        snapshot: {
          session_id: path.split('/').at(-1),
          status: 'ended',
          title: 'Scope detail',
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
          elapsed_us: 1_000_000,
          shots: [],
        },
        target,
        analysis,
        started_utc: '2026-11-01T12:00:00Z',
        updated_utc: '2026-11-01T12:00:00Z',
        timing: {
          duration_s: 1,
          average_interval_s: null,
          interval_sd_s: null,
          interval_stability_pct: null,
          intervals_s: [],
        },
      },
    });
  });
}

test('FR-REP-001 scope filters by discipline, mode and date range @viewing', async ({ page }) => {
  await mockSessions(page);
  await page.goto(`${base}/`);
  await page.getByRole('tab', { name: 'History' }).click();
  const library = page.getByRole('complementary', { name: 'Saved sessions' });
  const entries = library.locator('button.history-session strong');
  const shown = () => entries.allTextContents();
  await expect(entries).toHaveCount(4);

  await library.getByLabel('Discipline', { exact: true }).selectOption({ label: '10 m Air Pistol' });
  await expect.poll(shown).toEqual(['Scope pistol match', 'Scope pistol free']);
  await library.getByLabel('Session mode', { exact: true }).selectOption({ label: 'Free training' });
  await expect.poll(shown).toEqual(['Scope pistol free']);
  await library.getByLabel('Discipline', { exact: true }).selectOption({ label: 'All disciplines' });
  await expect.poll(shown).toEqual(['Scope rifle free', 'Scope pistol free']);
  await library.getByLabel('Session mode', { exact: true }).selectOption({ label: 'All modes' });
  await expect(entries).toHaveCount(4);

  await library.getByLabel('From date', { exact: true }).fill('2026-11-02');
  await expect.poll(shown).toEqual(['Scope rifle free', 'Scope pistol match']);
  await library.getByLabel('To date', { exact: true }).fill('2026-11-06');
  await expect.poll(shown).toEqual(['Scope pistol match']);

  // The filters are view settings of this browser (docs/13 §1.1).
  const stored = await page.evaluate(() => localStorage.getItem('oosst.v1.view.history.scope'));
  expect(JSON.parse(stored ?? '{}')).toMatchObject({ from: '2026-11-02', to: '2026-11-06' });
  await page.reload();
  await page.getByRole('tab', { name: 'History' }).click();
  await expect.poll(shown).toEqual(['Scope pistol match']);
  await library.getByLabel('From date', { exact: true }).fill('');
  await library.getByLabel('To date', { exact: true }).fill('');
  await expect(entries).toHaveCount(4);
  await expect(library).toContainText('4 of 4 sessions');
});
