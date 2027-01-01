import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { openSettings } from './settingsNav';
import { stopStation } from './stationProcess';
import { practiceAppSettings } from './appSettings';

// The external sensors from the settings to History (FR-SEN-002, FR-SEN-006,
// FR-SEN-009, FR-SEN-010). The test starts its own station with the four
// simulated sensors of `testdata/scenarios/sensors_ap10.json`. Its shot
// passes the aiming gate only with enough CPU time, so it runs in the last
// Playwright projects, alone.
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 1300;
const base = `http://127.0.0.1:${port}`;
const folder = join(tmpdir(), `oosst-e2e-sensors-${randomUUID()}`);
const TITLE = 'All sensors';
const HEART = 'Simulated heart rate sensor';
const FORCE = 'Simulated trigger force sensor';
const IMU = 'Simulated IMU';
const SENSORS = [HEART, 'Simulated respiration sensor', IMU, FORCE];

/** A small image, and one shot 8 s after the start. A script has 72 beats/min (docs/19 §4.6). */
function scenario(): string {
  const source = join(process.cwd(), '..', 'testdata', 'scenarios', 'sensors_ap10.json');
  const all = JSON.parse(readFileSync(source, 'utf8')) as Record<string, unknown>;
  const file = join(folder, 'scenario.json');
  writeFileSync(
    file,
    JSON.stringify({
      ...all,
      fps: 50,
      resolution: [320, 240],
      px_per_mm: 1,
      duration_s: 600,
      shots: { count: 1, fire_mode: 'air' },
      script: {
        path: [
          { t_s: 0, x_mm: 0, y_mm: -300 },
          { t_s: 2, x_mm: 0, y_mm: -300 },
          { t_s: 3, x_mm: 1, y_mm: 1 },
          { t_s: 11, x_mm: 1, y_mm: 1 },
        ],
        // 5 s of aiming before the shot: a slow computer finds the target
        // late, and the trace still has more than one heart beat.
        shots: [{ t_s: 8 }],
      },
    }),
  );
  return file;
}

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

async function post(request: APIRequestContext, path: string, data: unknown) {
  const response = await request.post(`${base}/api/v1/${path}`, { data });
  expect(response.ok(), await response.text()).toBe(true);
}

/** The tile of one quantity in the Live view. */
const tile = (page: Page, label: string) =>
  page
    .getByRole('region', { name: 'Sensor values' })
    .locator('.live-tile')
    .filter({ has: page.getByText(label, { exact: true }) })
    .locator('dd');

test('FR-SEN-002 FR-SEN-006 FR-SEN-009 FR-SEN-010 sensors from the settings to History', async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.goto(base);
  await openSettings(page, 'Camera');
  const devices = page.getByRole('region', { name: 'Devices' });
  const card = (name: string) => devices.getByRole('article', { name, exact: true });
  await expect(card('Simulator')).toBeVisible();
  await expect(devices.locator('[data-source-kind="sensor"]')).toHaveCount(0);

  // The owner turns the sensors on and selects each of them.
  await devices.getByLabel('Use external sensors').check();
  await expect(devices.locator('[data-source-kind="sensor"]')).toHaveCount(4);
  for (const name of SENSORS) {
    await expect(card(name).locator('.device-state')).toHaveText('Not selected');
    await card(name).getByRole('button', { name: 'Select' }).click();
    await expect(card(name).locator('.device-state')).toHaveText('Connected', { timeout: 15_000 });
  }
  await expect(card(HEART)).toContainText('Battery 80 % Signal 70 %');
  await expect(card(IMU)).toContainText(/Acceleration, Angular rate · \d+ Hz/);
  await expect(card(IMU)).toContainText(/Clock: (fine|medium) \(± \d+\.\d ms\)/, {
    timeout: 30_000,
  });
  await expect(card(HEART)).toContainText('Clock: coarse.');
  await devices.getByLabel('Show the sensor values in Live (this browser)').check();

  // A sensor that is away: its card, and a warning in the readiness.
  await post(request, 'simulator/events', {
    type: 'sensor_disconnect',
    t_s: 0,
    duration_s: 12,
    sensor: 'trigger_force',
  });
  await expect(card(FORCE).locator('.device-state')).toHaveText('Not connected', {
    timeout: 10_000,
  });
  await expect(card(FORCE).getByRole('alert')).toBeVisible();
  await page.locator('[data-readiness-indicator]').click();
  const item = page.locator('[data-readiness-item="sensors"]');
  await expect(item).toHaveAttribute('data-status', 'warn', { timeout: 10_000 });
  await expect(item).toContainText(`${FORCE} is not connected.`);
  await page.keyboard.press('Escape');
  await expect(card(FORCE).locator('.device-state')).toHaveText('Connected', {
    timeout: 30_000,
  });

  // A station that can connect a sensor has the panel in the Coach view.
  await page.getByRole('tab', { name: 'Coach', exact: true }).click();
  await page.getByText('Edit layout').click();
  const panels = page.getByRole('group', { name: 'Panels' });
  await panels.getByLabel('Show Sensors').check();
  await expect(page.locator('[data-panel="sensors"]')).toContainText('Heart rate');

  // The live values of a session. An old value is no value.
  await page.getByRole('tab', { name: 'Live', exact: true }).click();
  await expect(tile(page, 'Heart rate')).toHaveText('no data');
  await post(request, 'session', { title: TITLE, target_id: 'issf_10m_air_pistol', input_mode: 'camera' });
  await expect(tile(page, 'Heart rate')).toHaveText('72bpm', { timeout: 15_000 });
  await expect(tile(page, 'Breath rate')).toHaveText(/^\d+\.\d+\/min$/);
  await expect(tile(page, 'Acceleration')).toHaveText(/^-?[\d.]+ \/ -?[\d.]+ \/ -?[\d.]+g$/);
  await expect(tile(page, 'Angular rate')).toHaveText(/°\/s$/);
  await expect(tile(page, 'Trigger force')).toHaveText(/^-?[\d.]+N$/);
  const shots = async () =>
    ((await (await request.get(`${base}/api/v1/session`)).json()) as { shots: unknown[] }).shots.length;
  await expect.poll(shots, { timeout: 30_000 }).toBe(1);
  await post(request, 'simulator/events', {
    type: 'sensor_disconnect',
    t_s: 0,
    duration_s: 20,
    sensor: 'hr',
  });
  await expect(tile(page, 'Heart rate')).toHaveText('no data', { timeout: 15_000 });
  await expect(tile(page, 'Trigger force')).toHaveText(/N$/);
  await post(request, 'session/action', { name: 'session.end' });

  // History: one lane for each stream and unit, with the values of the shot.
  await page.reload();
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(TITLE) }).click();
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  const lanes = page.locator('[data-lane-id^="sensor:"]');
  const points = async (label: string) => {
    const lane = lanes.filter({ has: page.getByRole('heading', { name: label, exact: true }) });
    return Number(await lane.getAttribute('data-graph-points', { timeout: 10_000 }));
  };
  for (const label of ['Trigger force', 'Acceleration', 'Angular rate'])
    await expect.poll(() => points(label), label).toBeGreaterThan(1000);
  for (const [label, least] of [
    ['Heart rate', 1],
    ['Beat interval', 1],
    ['Breath', 50],
    ['Breath rate', 1],
  ] as const)
    await expect.poll(() => points(`${label} – time not exact`), label).toBeGreaterThan(least);
});
