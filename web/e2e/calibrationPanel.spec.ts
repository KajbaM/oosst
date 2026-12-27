import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { stopStation } from './stationProcess';
import { practiceAppSettings } from './appSettings';

// The calibration panel of the Coach view (FR-COACH-008, docs/13 §5.2).
// The test starts its own simulator station with a camera session and a
// temporary library, so the station stores calibration versions. Its
// shots pass the aiming gate only with enough CPU time, so it runs in the
// last Playwright project.
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 800;
const base = `http://127.0.0.1:${port}`;
const folder = join(tmpdir(), `oosst-e2e-calibration-panel-${randomUUID()}`);
const scenarios = join(process.cwd(), '..', 'testdata', 'scenarios');

type Point = { t_s: number; x_mm: number; y_mm: number };

/**
 * Five shots with the MPI (2, 2) mm, then a sixth shot at (2, 2) mm 30 s
 * later. Between the shots the aim leaves the target, so the trace
 * re-arms. The scenario runs at 50 fps and 320×240 px, so the simulated
 * camera does not fall behind on a loaded test machine.
 */
function scenario(): string {
  const scenario = JSON.parse(readFileSync(join(scenarios, 'cal_shots.json'), 'utf8')) as Record<
    string,
    unknown
  >;
  const hold = (from: number, to: number, x_mm: number, y_mm: number): Point[] => [
    { t_s: from, x_mm, y_mm },
    { t_s: to, x_mm, y_mm },
  ];
  const off = (from: number, to: number) => hold(from, to, 0, -300);
  const file = join(folder, 'scenario.json');
  writeFileSync(
    file,
    JSON.stringify({
      ...scenario,
      fps: 50,
      resolution: [320, 240],
      duration_s: 52,
      shots: { count: 6, fire_mode: 'air' },
      script: {
        path: [
          ...hold(0, 2, 1, 1),
          ...off(2.5, 4.5),
          ...hold(5, 6.5, 3, 1),
          ...off(7, 9),
          ...hold(9.5, 11, 2, 4),
          ...off(11.5, 13.5),
          ...hold(14, 15.5, 1, 3),
          ...off(16, 18),
          ...hold(18.5, 20, 3, 1),
          ...off(20.5, 47.5),
          ...hold(48, 50.5, 2, 2),
        ],
        shots: [{ t_s: 1.5 }, { t_s: 6 }, { t_s: 10.5 }, { t_s: 15 }, { t_s: 19.5 }, { t_s: 50 }],
      },
    }),
  );
  return file;
}

type LiveShot = { number: number; x_mm: number; y_mm: number; score_tenths: number };
type LiveSession = {
  session_id: string;
  shots: LiveShot[];
  corrections: { scope: string; first_shot: number; dx_mm: number }[];
};
type Version = { reason: string; params: { zero_mm: [number, number] } };

let station: ChildProcess | null = null;

test.beforeAll(async ({ request }) => {
  mkdirSync(folder, { recursive: true });
  station = spawn(
    join(process.cwd(), '..', 'target', 'debug', 'oosst-station'),
    ['--no-open', '--port', String(port), '--simulate', scenario()],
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

async function session(request: APIRequestContext): Promise<LiveSession> {
  return (await (await request.get(`${base}/api/v1/session`)).json()) as LiveSession;
}

async function version(request: APIRequestContext): Promise<Version> {
  const response = await request.get(
    `${base}/api/v1/calibration-profiles/current?target_id=issf_10m_air_pistol`,
  );
  return ((await response.json()) as { version: Version }).version;
}

/** Opens the Coach view and shows the calibration panel. */
async function openPanel(page: Page) {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.goto(`${base}/coach`);
  await page.getByText('Edit layout').click();
  await page.getByRole('group', { name: 'Panels' }).getByLabel('Show Calibration').check();
  const panel = page.locator('[data-panel="calibration"]');
  await panel.scrollIntoViewIfNeeded();
  return panel;
}

test('FR-COACH-008 calibration panel nudge, last-shot correction and MPI zero', async ({
  page,
  request,
  browser,
}) => {
  test.setTimeout(150_000);
  const created = await request.post(`${base}/api/v1/session`, {
    data: { title: 'Calibration panel', target_id: 'issf_10m_air_pistol', input_mode: 'camera' },
  });
  expect(created.ok()).toBe(true);
  await expect.poll(async () => (await session(request)).shots.length, { timeout: 40_000 }).toBe(5);
  const first = (await session(request)).shots;
  const panel = await openPanel(page);

  // Nudge: 2 mm right with the scope "current series".
  await panel.getByLabel('Nudge step').selectOption('2');
  await panel.getByLabel('Calibration scope').selectOption('series');
  await panel.getByRole('button', { name: 'Nudge right' }).click();
  await expect.poll(async () => (await session(request)).corrections.length).toBe(1);
  const nudged = await session(request);
  expect(nudged.corrections[0]).toEqual(expect.objectContaining({ scope: 'series', first_shot: 1 }));
  for (const [index, shot] of nudged.shots.entries()) {
    expect(shot.x_mm - first[index].x_mm).toBeCloseTo(2, 6);
    expect(shot.y_mm).toBeCloseTo(first[index].y_mm, 6);
  }

  // A second client shows the shots of the session.
  let corrected: LiveSession | null;
  const otherContext = await browser.newContext();
  const other = await otherContext.newPage();
  try {
    await other.setViewportSize({ width: 1440, height: 1000 });
    await other.goto(`${base}/coach`);
    const lastRow = other.locator('[data-panel="shots"] tbody tr[data-number="5"]');
    await expect(lastRow).toContainText((nudged.shots[4].score_tenths / 10).toFixed(1));

    // Last-shot correction with the scope "current series": the last shot goes to the centre.
    await panel.getByRole('button', { name: 'Adjust last shot' }).click();
    const bar = panel.getByRole('region', { name: 'Shot correction' });
    const canvas = panel.locator('canvas.target-canvas');
    const box = await canvas.boundingBox();
    if (!box) throw new Error('canvas not laid out');
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await expect
      .poll(async () => Math.abs(Number(await canvas.getAttribute('data-correction-x'))))
      .toBeLessThan(0.5);
    const point = {
      x: Number(await canvas.getAttribute('data-correction-x')),
      y: Number(await canvas.getAttribute('data-correction-y')),
    };
    await bar.getByRole('button', { name: 'Apply…' }).click();
    const dialog = page.getByRole('form', { name: 'Apply shot correction' });
    // The scope of the panel is the first choice.
    await expect(dialog.getByLabel(/Current series/)).toBeChecked();
    await dialog.getByRole('button', { name: 'Apply correction' }).click();
    await expect(bar).toHaveCount(0);
    await expect.poll(async () => (await session(request)).corrections.length).toBe(2);
    corrected = await session(request);
    expect(corrected.corrections[1]).toEqual(expect.objectContaining({ scope: 'series', first_shot: 1 }));
    const last = corrected.shots[4];
    expect(last.x_mm).toBeCloseTo(point.x, 6);
    expect(last.y_mm).toBeCloseTo(point.y, 6);
    for (const [index, shot] of corrected.shots.entries()) {
      expect(shot.x_mm - nudged.shots[index].x_mm).toBeCloseTo(last.x_mm - nudged.shots[4].x_mm, 6);
      expect(shot.y_mm - nudged.shots[index].y_mm).toBeCloseTo(last.y_mm - nudged.shots[4].y_mm, 6);
    }
    // Every client shows the moved shots.
    expect(last.score_tenths).not.toBe(nudged.shots[4].score_tenths);
    await expect(lastRow).toContainText((last.score_tenths / 10).toFixed(1));
    await expect(page.locator('[data-panel="shots"] tbody tr[data-number="5"]')).toContainText(
      (last.score_tenths / 10).toFixed(1),
    );
  } finally {
    await otherContext.close();
  }

  // MPI zero of the last 5 shots from now.
  await panel.getByLabel('Calibration scope').selectOption('from_now');
  await panel.getByLabel('MPI shots').fill('5');
  await panel.getByRole('button', { name: 'MPI zero' }).click();
  await expect.poll(async () => (await session(request)).corrections.length).toBe(3);
  const zeroed = await session(request);
  const mpi = zeroed.corrections[2];
  expect(mpi.scope).toBe('from_now');
  const meanX = zeroed.shots.reduce((sum, shot) => sum + shot.x_mm, 0) / 5;
  expect(mpi.dx_mm).toBeCloseTo(-meanX, 6);
  await expect(panel.getByRole('status', { name: 'MPI zero result' })).toContainText('Zero changed by');
  const stored = await version(request);
  expect(stored.reason).toBe('mpi');
  // The nudge pad of the panel shows the zero of the MPI version.
  const zeroText = (x: number, y: number) => `${x.toFixed(2)} / ${y.toFixed(2)} mm`;
  await expect(panel.getByLabel('Current zero')).toHaveText(zeroText(...stored.params.zero_mm));
  // "From now": the earlier shots keep their positions.
  expect(positions(zeroed)).toEqual(positions(corrected));
  // Later samples move by the MPI offset: a shot at the old MPI is at the centre.
  await expect.poll(async () => (await session(request)).shots.length, { timeout: 60_000 }).toBe(6);
  const sixth = (await session(request)).shots[5];
  expect(Math.abs(sixth.x_mm)).toBeLessThan(0.1);
  expect(Math.abs(sixth.y_mm)).toBeLessThan(0.1);

  // An excluded shot of the ended session is not the last shot: the
  // correction is for shot 5, and the station refuses a request for shot 6.
  const id = (await session(request)).session_id;
  const post = (path: string, data: object) => request.post(`${base}/api/v1/${path}`, { data });
  expect((await post('session/action', { name: 'session.end' })).ok()).toBe(true);
  const summary = page.getByRole('dialog', { name: 'End of session summary' });
  await summary.getByRole('button', { name: 'Keep session' }).click();
  const exclude = (excluded: boolean) => post(`sessions/${id}/exclude-shot`, { shot_number: 6, excluded });
  expect((await exclude(true)).ok()).toBe(true);
  const last = page.locator('[data-panel="shots"] tbody tr[data-number="6"]');
  await expect(last).toContainText('Excluded');
  await panel.getByRole('button', { name: 'Adjust last shot' }).click();
  const bar = panel.getByRole('region', { name: 'Shot correction' });
  await expect(bar).toContainText('Correct shot 5');
  const refused = await post('session/correct-shot', {
    shot_number: 6,
    x_mm: 0,
    y_mm: 0,
    scope: 'from_shot',
  });
  expect(refused.status()).toBe(409);
  // Shot 6 counts again: the point for shot 5 goes away.
  expect((await exclude(false)).ok()).toBe(true);
  await expect(bar).toHaveCount(0);
});

/** The positions of the first five shots. */
function positions(state: LiveSession | null): number[][] {
  return (state?.shots ?? []).slice(0, 5).map((shot) => [shot.x_mm, shot.y_mm]);
}
