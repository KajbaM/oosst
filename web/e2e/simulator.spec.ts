import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { stopStation } from './stationProcess';
import { practiceAppSettings } from './appSettings';

// Simulator fault and noise controls (FR-SIM-003, docs/19 §4.4). The tests
// start their own simulator station with the scenario
// `testdata/scenarios/e2e_disconnect.json` and a camera session. Each
// control posts one simulator event; the test then finds the banner or the
// state that the station gives for it. A viewer and a station without
// simulated devices show no controls.
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 900;
const base = `http://127.0.0.1:${port}`;
const scenario = join(process.cwd(), '..', 'testdata', 'scenarios', 'e2e_disconnect.json');
const folder = join(tmpdir(), `oosst-e2e-simulator-${randomUUID()}`);

let station: ChildProcess | null = null;

test.describe.configure({ mode: 'serial' });

test.beforeAll(async ({ request }) => {
  mkdirSync(folder, { recursive: true });
  station = spawn(
    join(process.cwd(), '..', 'target', 'debug', 'oosst-station'),
    ['--no-open', '--port', String(port), '--simulate', scenario],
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

interface SoundEvent {
  t_us: number;
  t_onset_us?: number;
  accepted: boolean;
  reason: string | null;
}

async function openControls(page: Page) {
  await page.goto(`${base}/`);
  await page.getByRole('tab', { name: 'Diagnostics' }).click();
  const controls = page.getByRole('region', { name: 'Simulator controls' });
  await expect(controls).toBeVisible();
  return controls;
}

/** Sets the parameter of one control, clicks Inject and gives the stored event. */
async function inject(page: Page, label: string, parameter: string, value: string) {
  const controls = page.getByRole('region', { name: 'Simulator controls' });
  await controls.getByLabel(`${label} ${parameter}`, { exact: true }).fill(value);
  const posted = page.waitForResponse(
    (response) =>
      response.url().endsWith('/api/v1/simulator/events') && response.request().method() === 'POST',
  );
  await controls.getByRole('button', { name: `Inject ${label.toLowerCase()}`, exact: true }).click();
  const response = await posted;
  expect(response.ok()).toBe(true);
  const body = (await response.json()) as { event: Record<string, unknown> & { t_s: number } };
  await expect(controls.getByRole('status')).toContainText(`${label} injected`);
  return { request: response.request().postDataJSON() as Record<string, unknown>, event: body.event };
}

async function stateValue(page: Page, key: string): Promise<number> {
  const value = await page.locator(`[data-sim-value="${key}"]`).getAttribute('data-value');
  return Number(value);
}

/** The scenario time of session time 0, µs. */
async function sessionOrigin(request: APIRequestContext): Promise<number> {
  const status = (await (await request.get(`${base}/api/v1/simulator`)).json()) as {
    session_origin_us: number | null;
  };
  expect(status.session_origin_us).not.toBeNull();
  return status.session_origin_us ?? 0;
}

/** Waits for the sound decision at the injected time and gives it. */
async function decisionAt(request: APIRequestContext, scenarioS: number): Promise<SoundEvent | undefined> {
  const at = Math.round(scenarioS * 1e6) - (await sessionOrigin(request));
  let found: SoundEvent | undefined;
  await expect
    .poll(
      async () => {
        const session = (await (await request.get(`${base}/api/v1/session`)).json()) as {
          sound_events?: SoundEvent[];
        };
        found = session.sound_events?.find(
          (event) => Math.abs((event.t_onset_us ?? event.t_us) - at) <= 100_000,
        );
        return found !== undefined;
      },
      { timeout: 10_000 },
    )
    .toBe(true);
  return found;
}

test('FR-SIM-003 each simulator control posts its event and the station shows the result', async ({
  page,
  request,
}) => {
  test.setTimeout(150_000);
  const created = await request.post(`${base}/api/v1/session`, {
    data: { title: 'Simulator controls', target_id: 'issf_10m_air_pistol', input_mode: 'camera' },
  });
  expect(created.ok()).toBe(true);
  const controls = await openControls(page);
  await expect(page.getByLabel('Session status')).toContainText('running');

  // Camera disconnect: the camera banner shows, and the station reconnects.
  const camera = await inject(page, 'Camera disconnect', 'duration (s)', '3');
  expect(camera.request).toMatchObject({ type: 'camera_disconnect', duration_s: 3 });
  const cameraBanner = page.locator('.banner').filter({ hasText: 'Camera lost' });
  await expect(cameraBanner).toBeVisible({ timeout: 15_000 });
  await expect(controls.locator('[data-sim-value="camera"]')).toHaveText('Lost');
  await expect(cameraBanner).toBeHidden({ timeout: 30_000 });
  await expect(controls.locator('[data-sim-value="camera"]')).toHaveText('Connected');

  // Microphone disconnect: the microphone banner shows, and the station reconnects.
  const microphone = await inject(page, 'Microphone disconnect', 'duration (s)', '3');
  expect(microphone.request).toMatchObject({ type: 'microphone_disconnect', duration_s: 3 });
  const microphoneBanner = page.locator('.banner').filter({ hasText: 'Microphone lost' });
  await expect(microphoneBanner).toBeVisible({ timeout: 15_000 });
  await expect(microphoneBanner).toBeHidden({ timeout: 30_000 });

  // Clock jump: the audio clock model resynchronises.
  await expect.poll(() => stateValue(page, 'microphone_disconnects')).toBeGreaterThan(0);
  const resyncs = await stateValue(page, 'clock_resyncs');
  const jump = await inject(page, 'Clock jump', 'jump (ms)', '50');
  expect(jump.request).toMatchObject({ type: 'clock_jump', jump_ms: 50 });
  await expect.poll(() => stateValue(page, 'clock_resyncs'), { timeout: 10_000 }).toBeGreaterThan(resyncs);

  // Audio dropout: the microphone loses samples.
  const lost = await stateValue(page, 'samples_lost');
  const dropout = await inject(page, 'Audio dropout', 'duration (s)', '0.5');
  expect(dropout.request).toMatchObject({ type: 'audio_dropout', duration_s: 0.5 });
  await expect.poll(() => stateValue(page, 'samples_lost'), { timeout: 10_000 }).toBeGreaterThan(lost);

  // Neighbour shot and handling noise: the station rejects the sound.
  // G5 (relative level) applies only after 3 accepted shots of the session
  // (docs/09 §5). The disconnects above reject the shots in their time, so
  // wait for the scenario shots that give G5 its reference.
  await expect
    .poll(
      async () => {
        const session = (await (await request.get(`${base}/api/v1/session`)).json()) as {
          sound_events?: SoundEvent[];
        };
        return session.sound_events?.filter((event) => event.accepted).length ?? 0;
      },
      { timeout: 30_000 },
    )
    .toBeGreaterThanOrEqual(3);
  // A sound in the refractory time after the previous sound is not a new
  // candidate, so the next injection waits that time out.
  const refractoryMs = (
    (await (await request.get(`${base}/api/v1/settings/app`)).json()) as {
      settings: { audio: { refractory_ms: number } };
    }
  ).settings.audio.refractory_ms;
  for (const [label, type, value] of [
    ['Neighbour shot', 'neighbour_shot', '-26'],
    ['Handling noise', 'handling_noise', '-20'],
  ] as const) {
    const noise = await inject(page, label, 'peak (dBFS)', value);
    expect(noise.request).toMatchObject({ type, db: Number(value) });
    const decision = await decisionAt(request, noise.event.t_s);
    expect(decision?.accepted, `${type}: ${decision?.reason}`).toBe(false);
    await expect(page.locator('[data-toast-key="trigger"]')).toContainText('Shot trigger rejected');
    await page.waitForTimeout(refractoryMs + 200);
  }
  await expect.poll(() => stateValue(page, 'events')).toBe(6);
});

/** FR-DATA-011: the owner records the camera images, downloads the file and deletes it. */
test('FR-DATA-011 record, download and delete the camera images', async ({ page, request }) => {
  test.setTimeout(90_000);
  // The session of the test before this one can still run; then the station refuses this one.
  const session = { title: 'Images', target_id: 'issf_10m_air_pistol', input_mode: 'camera' };
  await request.post(`${base}/api/v1/session`, { data: session });
  await expect
    .poll(
      async () => {
        const answer = await request.get(`${base}/api/v1/diagnostics`);
        const doc = (await answer.json()) as { camera: { performance?: { running?: boolean } } };
        return doc.camera.performance?.running;
      },
      { timeout: 20_000 },
    )
    .toBe(true);
  await page.goto(`${base}/`);
  await page.getByRole('tab', { name: 'Diagnostics' }).click();
  const card = page.getByRole('region', { name: 'Camera images' });
  const status = card.getByRole('status');
  const start = card.getByRole('button', { name: 'Record camera images' });
  await start.click();
  await expect(status).toContainText('OOSST records');
  await expect(start).toBeDisabled();
  await expect(status).toContainText('The file is ready', { timeout: 40_000 });

  const download = page.waitForEvent('download');
  await card.getByRole('button', { name: 'Download the images' }).click();
  expect((await download).suggestedFilename()).toBe('oosst-camera-images.tar');
  await card.getByRole('button', { name: 'Delete the images' }).click();
  await expect(status).toBeEmpty();
  await expect(card.getByRole('button', { name: 'Delete the images' })).toHaveCount(0);
});

test('FR-SIM-003 a viewer sees no simulator controls', async ({ page }) => {
  const snapshot = {
    session_id: 'viewer-fixture',
    status: 'running',
    title: 'Viewer fixture',
    target_id: 'issf_10m_air_pistol',
    input_mode: 'camera',
    elapsed_us: 0,
    shots: [],
  };
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: snapshot }));
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    socket.onMessage((message) => {
      const hello = JSON.parse(String(message)) as { type: string };
      if (hello.type !== 'hello') return;
      socket.send(
        JSON.stringify({
          type: 'welcome',
          data: { epoch: 'sim-e2e', channels: {}, role: 'viewer', permissions: [] },
        }),
      );
      socket.send(JSON.stringify({ type: 'state', data: snapshot }));
    });
  });
  await page.goto(`${base}/`);
  await expect(page.getByLabel('Role', { exact: true })).toHaveText('VIEWER');
  await page.getByRole('tab', { name: 'Diagnostics' }).click();
  await expect(page.getByRole('region', { name: 'Station diagnostics' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Simulator controls' })).toHaveCount(0);
});

test('FR-SIM-003 a station without simulated devices shows no simulator controls', async ({ page }) => {
  // The shared station of the other tests runs with native devices.
  await page.goto('/');
  await page.getByRole('tab', { name: 'Diagnostics' }).click();
  await expect(page.getByRole('region', { name: 'Station diagnostics' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Simulator controls' })).toHaveCount(0);
});
