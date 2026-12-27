import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { openAdvanced, openSettings, selectSettingsGroup } from './settingsNav';
import { practiceAppSettings } from './appSettings';

// Device tests need a station with simulated devices (`--simulate
// testdata/scenarios/e2e_devices.json`): a 100 fps GREY 160×120 camera on a
// simulated USB 1.1 link, with controls of every type. The tests start
// their own station on their own port and stop it at the end, so the
// shared station of the other tests is not affected.
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 200;
const base = `http://127.0.0.1:${port}`;
const camera = 'oosst-sim-camera';
const control = {
  brightness: String(0x00980900),
  powerLine: String(0x00980918),
  autoExposure: String(0x009a0901),
  exposure: String(0x009a0902),
  dynamicFramerate: String(0x009a0903),
  linkFrequency: String(0x009f0901),
  bitmask: String(0x00981902),
};

let station: ChildProcess | null = null;

test.describe.configure({ mode: 'serial' });

test.beforeAll(async ({ request }) => {
  const id = randomUUID();
  station = spawn(
    join(process.cwd(), '..', 'target', 'debug', 'oosst-station'),
    [
      '--no-open',
      '--port',
      String(port),
      '--simulate',
      join('..', 'testdata', 'scenarios', 'e2e_devices.json'),
    ],
    {
      env: {
        ...process.env,
        OOSST_PORT: String(port),
        OOSST_HISTORY_PATH: join(tmpdir(), `oosst-e2e-devices-${id}.db`),
        OOSST_SETTINGS_PATH: join(tmpdir(), `oosst-e2e-devices-${id}.json`),
        OOSST_APP_SETTINGS_PATH: practiceAppSettings(join(tmpdir(), `oosst-e2e-devices-${id}-app.json`)),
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

test.afterAll(() => {
  station?.kill();
  station = null;
});

async function controlValue(request: APIRequestContext, id: string): Promise<unknown> {
  const list = (await (await request.get(`${base}/api/v1/devices/cameras/${camera}/controls`)).json()) as {
    id: string;
    current: unknown;
  }[];
  return list.find((item) => item.id === id)?.current;
}

async function openCameraSettings(page: Page) {
  await page.goto(`${base}/`);
  await openSettings(page, 'Camera');
  await expect(page.getByRole('heading', { level: 1, name: 'Camera', exact: true })).toBeVisible();
  await expect(page.locator('#camera-device')).toHaveValue(camera);
}

test('FR-CAP-002 the mode picker shows the USB bandwidth and applies the suggested lower mode', async ({
  page,
  request,
}) => {
  await openCameraSettings(page);
  const note = page.getByRole('status', { name: 'USB bandwidth' });
  await expect(note).toContainText('Bandwidth about 1.9 MB/s of 1.0 MB/s (12 Mbit/s USB link)');
  await expect(note).toContainText('not enough USB bandwidth');
  await expect(page.getByLabel('Camera identity')).toContainText('12 Mbit/s');
  // NFR-PORT-001: the section names the camera back end, here the simulator, never a Linux name.
  await expect(page.getByTestId('camera-backend')).toHaveText('SIMULATOR');
  await note.getByRole('button', { name: 'Use GREY 160×120 at 25 fps' }).click();
  await expect(note).toContainText('Bandwidth about 0.5 MB/s');
  await expect(note).not.toContainText('not enough');
  // FR-SET-001: no Apply mode button; the suggested mode applies at once.
  await expect(page.getByRole('button', { name: 'Apply mode' })).toHaveCount(0);
  await expect(page.locator('.active-mode-note')).toContainText('Active: GREY 160×120 · 25.0 fps');
  const settings = (await (await request.get(`${base}/api/v1/settings`)).json()) as {
    modes: Record<string, { interval_numerator: number; interval_denominator: number }>;
  };
  expect(settings.modes[camera]).toMatchObject({ interval_numerator: 4, interval_denominator: 100 });
});

test('E2E-08 FR-SET-002 simulated camera controls of every type render, set and read back', async ({
  page,
  request,
}) => {
  await openCameraSettings(page);
  for (const kind of ['int', 'bool', 'menu', 'int_menu', 'button', 'bitmask']) {
    await expect(page.locator(`[data-control-kind="${kind}"]`).first()).toBeVisible();
  }
  await expect(page.locator('.settings-count')).toHaveText('10 CONTROLS');

  // int: number input, debounced write, read-back.
  await page.getByLabel('Brightness', { exact: true }).fill('200');
  await page.getByLabel('Brightness', { exact: true }).press('Enter');
  await expect.poll(() => controlValue(request, control.brightness)).toBe(200);
  // Read-only and inactive controls are disabled and show why.
  const pixelRate = page.locator('.control-row', { hasText: 'Pixel Rate' });
  await expect(pixelRate).toContainText('Read-only');
  await expect(pixelRate.getByLabel('Pixel Rate', { exact: true })).toBeDisabled();
  const exposure = page.locator('.control-row', { hasText: 'Exposure Time, Absolute' });
  await expect(exposure).toContainText('Inactive while Auto Exposure is on');
  await expect(exposure.getByLabel('Exposure Time, Absolute', { exact: true })).toBeDisabled();
  // menu: Manual Mode makes the exposure active.
  await page.getByLabel('Auto Exposure', { exact: true }).selectOption({ label: 'Manual Mode' });
  await expect.poll(() => controlValue(request, control.autoExposure)).toBe(1);
  await expect(exposure.getByLabel('Exposure Time, Absolute', { exact: true })).toBeEnabled();
  await exposure.getByLabel('Exposure Time, Absolute', { exact: true }).fill('20');
  await exposure.getByLabel('Exposure Time, Absolute', { exact: true }).press('Enter');
  await expect.poll(() => controlValue(request, control.exposure)).toBe(20);
  // bool, menu, int menu and bitmask.
  await page.getByLabel('Exposure, Dynamic Framerate', { exact: true }).check();
  await expect.poll(() => controlValue(request, control.dynamicFramerate)).toBe(true);
  await page.getByLabel('Power Line Frequency', { exact: true }).selectOption({ label: '60 Hz' });
  await expect.poll(() => controlValue(request, control.powerLine)).toBe(2);
  await page.getByLabel('Link Frequency', { exact: true }).selectOption({ label: '384000000' });
  await expect.poll(() => controlValue(request, control.linkFrequency)).toBe(1);
  await page.getByLabel('Test Pattern Flags bit 2').check();
  await expect.poll(() => controlValue(request, control.bitmask)).toBe(4);
  await page.getByLabel('Test Pattern Flags bit 0').check();
  await expect.poll(() => controlValue(request, control.bitmask)).toBe(5);
  // The values are stored and survive a reload of the page.
  const saved = (await (await request.get(`${base}/api/v1/settings`)).json()) as {
    controls: Record<string, Record<string, unknown>>;
  };
  expect(saved.controls[camera]).toMatchObject({
    [control.brightness]: 200,
    [control.powerLine]: 2,
    [control.bitmask]: 5,
  });
  await page.reload();
  await openSettings(page, 'Camera');
  await expect(page.getByLabel('Brightness', { exact: true })).toHaveValue('200');
  // button: Restore Defaults sets the device values to their defaults.
  await page.getByRole('button', { name: 'Restore Defaults' }).click();
  await expect.poll(() => controlValue(request, control.brightness)).toBe(128);
  await expect(page.getByLabel('Brightness', { exact: true })).toHaveValue('128');
  await expect(page.getByLabel('Auto Exposure', { exact: true })).toHaveValue('3');
});

test('FR-CAP-006 a control waits 180 ms, writes its last value only and shows a different read-back', async ({
  page,
}) => {
  await openCameraSettings(page);
  const writes: { id: string; value: unknown; at: number }[] = [];
  await page.route(`**/api/v1/devices/cameras/${camera}/controls/*`, async (route) => {
    const id = new URL(route.request().url()).pathname.split('/').pop() ?? '';
    const { value } = route.request().postDataJSON() as { value: number };
    writes.push({ id, value, at: Date.now() });
    // The camera keeps an even brightness only.
    const kept = id === String(control.brightness) ? value - (value % 2) : value;
    await route.fulfill({ json: kept });
  });
  const brightness = page.getByLabel('Brightness', { exact: true });
  const row = page.locator('.control-row', { hasText: 'Brightness' });
  const started = Date.now();
  // The slider sends each move; the number field sends a complete value only.
  const slider = page.getByLabel('Brightness slider', { exact: true });
  for (const value of ['141', '143', '145']) await slider.fill(value);
  // Another control has its own timer.
  await page.getByLabel('Test Pattern Flags bit 2').check();
  await expect(row.locator('.control-mismatch')).toHaveText('The camera kept 144 instead of 145');
  await expect(brightness).toHaveValue('144');
  const sent = writes.filter((write) => write.id === String(control.brightness));
  expect(sent.map((write) => write.value)).toEqual([145]);
  expect(sent[0].at - started).toBeGreaterThanOrEqual(180);
  await expect
    .poll(() => writes.filter((write) => write.id === String(control.bitmask)).map((write) => write.value))
    .toEqual([4]);
  // The mark is amber: the warning colour of the theme.
  const colours = await row.locator('.control-mismatch').evaluate((mark) => {
    const probe = document.createElement('span');
    probe.style.color = 'var(--c-orange-64)';
    mark.append(probe);
    const result = [getComputedStyle(mark).color, getComputedStyle(probe).color];
    probe.remove();
    return result;
  });
  expect(colours[0]).toBe(colours[1]);
  // A write that the camera keeps removes the mark.
  await brightness.fill('150');
  await brightness.press('Enter');
  await expect(row.locator('.control-mismatch')).toHaveCount(0);
});

test('FR-CAP-012 a low delivered frame rate shows a warning', async ({ page, request }) => {
  const created = await request.post(`${base}/api/v1/session`, {
    data: { title: 'Frame rate test', target_id: 'issf_10m_air_pistol', input_mode: 'camera' },
  });
  expect(created.ok()).toBe(true);
  await page.goto(`${base}/`);
  await expect(page.getByText('RUNNING')).toBeVisible();
  const rateBanner = page.locator('.banner').filter({ hasText: 'Camera delivers' });
  // Auto-exposure priority halves the delivered rate of the simulated camera.
  for (const [id, value] of [
    [control.autoExposure, 3],
    [control.dynamicFramerate, true],
  ] as const) {
    const response = await request.put(`${base}/api/v1/devices/cameras/${camera}/controls/${id}`, {
      data: { value },
    });
    expect(response.ok()).toBe(true);
  }
  await expect(rateBanner).toBeVisible({ timeout: 15_000 });
  await expect(rateBanner).toContainText('of the requested 25 fps');
  await expect(rateBanner).toContainText('Exposure, Dynamic Framerate');
  const response = await request.put(
    `${base}/api/v1/devices/cameras/${camera}/controls/${control.dynamicFramerate}`,
    { data: { value: false } },
  );
  expect(response.ok()).toBe(true);
  await expect(rateBanner).toBeHidden({ timeout: 15_000 });
});

test('FR-CAP-008 a microphone disconnect shows a banner and the station reconnects it', async ({
  page,
  request,
}) => {
  await page.goto(`${base}/`);
  await expect(page.getByText('RUNNING')).toBeVisible();
  const injected = await request.post(`${base}/api/v1/simulator/events`, {
    data: { type: 'microphone_disconnect', t_s: 0.2, duration_s: 5 },
  });
  expect(injected.ok()).toBe(true);
  const banner = page.locator('.banner').filter({ hasText: 'Microphone lost' });
  await expect(banner).toBeVisible({ timeout: 10_000 });
  await expect(banner).toContainText('Reconnecting');
  await expect(banner).toBeHidden({ timeout: 20_000 });
  const audio = (await (await request.get(`${base}/api/v1/audio`)).json()) as {
    running: boolean;
    link: { status: string; recoveries: number; last_detection_ms: number };
  };
  expect(audio.running).toBe(true);
  expect(audio.link.status).toBe('connected');
  expect(audio.link.recoveries).toBe(1);
  expect(audio.link.last_detection_ms).toBeLessThanOrEqual(1000);
});

test('FR-DET-012 a debug view draws the detection vectors over the preview', async ({ page, request }) => {
  // The 25 fps mode fits the simulated USB 1.1 link.
  const mode = await request.put(`${base}/api/v1/devices/cameras/${camera}/mode`, {
    data: { fourcc: 'GREY', width: 160, height: 120, interval_numerator: 4, interval_denominator: 100 },
  });
  expect(mode.ok()).toBe(true);
  const debugFrames = async () =>
    (
      (await (await request.get(`${base}/api/v1/devices/cameras/${camera}/performance`)).json()) as {
        debug?: { frames: number };
      } | null
    )?.debug?.frames ?? -1;
  await openCameraSettings(page);
  await page.getByRole('button', { name: 'Start preview' }).click();
  await expect(page.locator('.camera-preview-image')).toBeVisible();
  // The counter is cumulative over earlier previews of this camera. Without
  // a debug request it must not increase while frames are processed.
  await expect.poll(debugFrames).toBeGreaterThanOrEqual(0);
  const before = await debugFrames();
  await page.waitForTimeout(500);
  expect(await debugFrames()).toBe(before);
  // The preview keeps its stream in the Detection group (FR-SET-013).
  await selectSettingsGroup(page, 'Detection');
  await page.getByLabel('Debug view').selectOption('all');
  const overlay = page.getByRole('img', { name: 'Detection debug overlay' });
  await expect(overlay).toHaveAttribute('data-view', 'all');
  await expect(overlay.locator('rect.debug-roi').first()).toBeAttached();
  await expect(overlay.locator('image.debug-mask')).toBeAttached();
  // The calibrated centre crosshair: p0 of the 160×120 frame, zero 0 (docs/08 §8.2).
  const centre = overlay.locator('path.debug-centre');
  await expect(centre).toHaveAttribute('data-u', '79.5');
  await expect(centre).toHaveAttribute('data-v', '59.5');
  await expect.poll(debugFrames).toBeGreaterThan(before);
  await page.getByLabel('Debug view').selectOption('raw');
  await expect(overlay).toHaveCount(0);
  await page.getByRole('button', { name: 'Stop preview' }).click();
});

test('FR-SET-004 the Detection page debug view shows the overlay on the preview', async ({
  page,
  request,
}) => {
  // The 25 fps mode fits the simulated USB 1.1 link.
  const mode = await request.put(`${base}/api/v1/devices/cameras/${camera}/mode`, {
    data: { fourcc: 'GREY', width: 160, height: 120, interval_numerator: 4, interval_denominator: 100 },
  });
  expect(mode.ok()).toBe(true);
  await openCameraSettings(page);
  await selectSettingsGroup(page, 'Detection');
  const detection = page.getByRole('region', { name: 'Detection methods' });
  const debugView = detection.getByLabel('Debug view');
  // The debug view needs the preview.
  await expect(debugView).toBeDisabled();
  await expect(detection).toContainText('Start the camera preview to see the debug overlay.');
  // The Detection page holds the only debug view selector.
  await expect(page.getByLabel('Debug view')).toHaveCount(1);
  await page.getByRole('button', { name: 'Start preview' }).click();
  await expect(page.locator('.camera-preview-image')).toBeVisible();
  await expect(debugView).toBeEnabled();
  await debugView.selectOption('edges+fit');
  const overlay = page.getByRole('img', { name: 'Detection debug overlay' });
  await expect(overlay).toHaveAttribute('data-view', 'edges+fit');
  await expect(overlay.locator('.debug-edge-inlier').first()).toBeAttached();
  await expect(overlay.locator('.debug-fit')).toBeAttached();
  await expect(overlay.locator('image.debug-mask')).toHaveCount(0);
  await debugView.selectOption('mask');
  await expect(overlay).toHaveAttribute('data-view', 'mask');
  await expect(overlay.locator('image.debug-mask')).toBeAttached();
  await debugView.selectOption('raw');
  await expect(overlay).toHaveCount(0);
  await page.getByRole('button', { name: 'Stop preview' }).click();
  await expect(debugView).toBeDisabled();
});

test('FR-DET-013 FR-DET-014 a running camera shows the disc radius and uses a changed gate at once', async ({
  page,
  request,
}) => {
  const mode = await request.put(`${base}/api/v1/devices/cameras/${camera}/mode`, {
    data: { fourcc: 'GREY', width: 160, height: 120, interval_numerator: 4, interval_denominator: 100 },
  });
  expect(mode.ok()).toBe(true);
  const tracker = async () => {
    const answer = await request.get(`${base}/api/v1/devices/cameras/${camera}/performance`);
    return ((await answer.json()) as { tracker: Record<string, number> }).tracker;
  };
  const patchGate = async (gate: Record<string, number | null>) => {
    const answer = await request.patch(`${base}/api/v1/settings/app`, { data: { gate } });
    expect(answer.ok()).toBe(true);
  };
  await openCameraSettings(page);
  await selectSettingsGroup(page, 'Detection');
  await page.getByRole('button', { name: 'Start preview' }).click();
  await expect(page.locator('.camera-preview-image')).toBeVisible();

  // The graph has a bin for each frame and names the median and the spread.
  const graph = page.getByRole('figure', { name: 'Disc radius' });
  await graph.scrollIntoViewIfNeeded();
  await expect(graph.locator('figcaption')).toContainText(
    /\d+\.\d px · spread \d+\.\d\d % \(stable, limit 2 %\)/,
  );
  const canvas = graph.locator('canvas');
  await expect.poll(async () => Number(await canvas.getAttribute('data-bins'))).toBeGreaterThan(20);
  const drawn = await canvas.evaluate((element: HTMLCanvasElement) => {
    const { data } = element.getContext('2d')!.getImageData(0, 0, element.width, element.height);
    return data.some((value) => value > 0);
  });
  expect(drawn).toBe(true);
  // The table shows the same disc for D1 and D2.
  const row = (name: RegExp) =>
    page.getByRole('status', { name: 'Detection cost' }).getByRole('row', { name }).getByRole('cell');
  const median = parseFloat((await graph.locator('figcaption span').textContent())!);
  // A row shows one frame. The simulated shooter also aims away from the
  // target. A frame without the full disc gives a weak candidate with another
  // radius, so the test waits for a frame with the disc.
  for (const name of [/D1 · threshold blob/, /D2 · edge fit/]) {
    await expect
      .poll(async () => Math.abs(parseFloat((await row(name).nth(5).textContent())!) - median), {
        timeout: 15_000,
      })
      .toBeLessThan(1);
    await expect(row(name).nth(4)).toHaveText(/^\d+\.\d, \d+\.\d$/, { timeout: 15_000 });
  }

  // A stricter gate acts on the next frames of the running pipeline. The
  // counters continue, because the detection settings did not change.
  // The frames without the target also count as rejected. Over a full cycle
  // of the shooter they are the smaller part.
  await expect
    .poll(
      async () => {
        const now = await tracker();
        return now.rej_confidence / now.processed;
      },
      { timeout: 15_000 },
    )
    .toBeLessThan(0.5);
  const before = await tracker();
  try {
    await patchGate({ min_confidence: 1 });
    await expect
      .poll(async () => (await tracker()).rej_confidence)
      .toBeGreaterThan(before.rej_confidence + 10);
    expect((await tracker()).processed).toBeGreaterThan(before.processed);
    await patchGate({ min_confidence: null });
    const strict = await tracker();
    await expect.poll(async () => (await tracker()).valid).toBeGreaterThan(strict.valid + 10);
  } finally {
    await patchGate({ min_confidence: null });
  }
  await page.getByRole('button', { name: 'Stop preview' }).click();
});

test('FR-DET-001 FR-DET-002 FR-DET-008 settings in % of the image width show the px value of the active mode', async ({
  page,
  request,
}) => {
  // The 160 px wide mode: 1 % of the image width is 1.6 px.
  const mode = await request.put(`${base}/api/v1/devices/cameras/${camera}/mode`, {
    data: { fourcc: 'GREY', width: 160, height: 120, interval_numerator: 4, interval_denominator: 100 },
  });
  expect(mode.ok()).toBe(true);
  await openCameraSettings(page);
  await selectSettingsGroup(page, 'Detection');
  await openAdvanced(page);
  const field = (key: string) =>
    page.locator('.settings-field').filter({ has: page.locator(`[data-setting-key="${key}"]`) });
  const hints: [string, string, string][] = [
    ['gate.jump_pct', 'Jump tolerance', '4.8 px'],
    ['d1.r_min_pct', 'Minimum radius', '1.3 px'],
    ['d1.r_max_pct', 'Maximum radius', '72.0 px'],
    ['d2.inlier_tol_pct', 'Inlier tolerance', '0.1 px'],
  ];
  for (const [key, label, px] of hints) {
    const shown = field(key);
    await expect(shown.locator('label').first()).toHaveText(label);
    await expect(shown.locator('.settings-field-unit')).toHaveText('% of image width');
    await expect(shown.locator('.settings-field-px')).toHaveText(
      `${px} in the active camera mode (160 px wide)`,
    );
  }
  // The hint follows the input text before the value applies.
  await field('gate.jump_pct').locator('input').fill('2.5');
  await expect(field('gate.jump_pct').locator('.settings-field-px')).toHaveText(
    '4.0 px in the active camera mode (160 px wide)',
  );
});

test('FR-COACH-002 camera panel shows the overlay and stops the stream when hidden', async ({
  page,
  request,
}) => {
  // The 25 fps mode fits the simulated USB 1.1 link.
  const mode = await request.put(`${base}/api/v1/devices/cameras/${camera}/mode`, {
    data: { fourcc: 'GREY', width: 160, height: 120, interval_numerator: 4, interval_denominator: 100 },
  });
  expect(mode.ok()).toBe(true);
  // The panel shows the camera of a camera session.
  const current = (await (await request.get(`${base}/api/v1/session`)).json()) as {
    status: string;
    input_mode: string;
  };
  if (current.status !== 'running' || current.input_mode !== 'camera') {
    const created = await request.post(`${base}/api/v1/session`, {
      data: { title: 'Coach camera test', target_id: 'issf_10m_air_pistol', input_mode: 'camera' },
    });
    expect(created.ok()).toBe(true);
  }
  // The preview counters of the selected camera in diagnostics (A10).
  const counters = async () => {
    const doc = (await (await request.get(`${base}/api/v1/diagnostics`)).json()) as {
      camera: { performance: { preview_sent: number; debug: { frames: number } } | null };
    };
    return {
      preview: doc.camera.performance?.preview_sent ?? -1,
      debug: doc.camera.performance?.debug.frames ?? -1,
    };
  };
  // The station counts no preview frames and no debug frames for the client.
  const stopped = async () => {
    const first = await counters();
    await page.waitForTimeout(600);
    const second = await counters();
    return first.preview === second.preview && first.debug === second.debug;
  };
  const streams = async () => {
    const first = await counters();
    await expect.poll(async () => (await counters()).preview).toBeGreaterThan(first.preview);
    await expect.poll(async () => (await counters()).debug).toBeGreaterThan(first.debug);
  };

  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto(`${base}/coach`);
  await expect(page.locator('[data-panel="session"]').getByText('RUNNING')).toBeVisible();
  await page.getByText('Edit layout').click();
  const show = page.getByRole('group', { name: 'Panels' }).getByLabel('Show Camera preview');
  await show.uncheck();
  await expect.poll(stopped, { timeout: 10_000 }).toBe(true);

  // The visible panel shows the preview with the circle, the calibrated
  // centre crosshair, the fps and the confidence.
  await show.check();
  const panel = page.locator('[data-panel="camera"]');
  // The panel streams only while it is on the screen.
  await panel.scrollIntoViewIfNeeded();
  await expect(panel.locator('img.camera-preview-image')).toBeVisible();
  // The image and the overlay turn with the calibration orientation and roll (docs/10 §3).
  await expect(panel.locator('.camera-preview-oriented')).toHaveAttribute(
    'style',
    /transform: rotate\(-?[\d.]+deg\) scale\(-?[\d.]+, -?[\d.]+\)/,
  );
  const debugView = panel.getByLabel('Debug view');
  for (const view of ['raw', 'roi', 'edges+fit', 'mask'])
    await expect(debugView.locator(`option[value="${view}"]`)).toHaveCount(1);
  await debugView.selectOption('roi');
  const overlay = panel.getByRole('img', { name: 'Detection debug overlay' });
  await expect(overlay).toHaveAttribute('data-view', 'roi');
  await expect(overlay.locator('circle.debug-fit')).toBeAttached();
  // p0 of the 160×120 frame, zero 0 (docs/08 §8.2).
  const centre = overlay.locator('path.debug-centre');
  await expect(centre).toHaveAttribute('data-u', '79.5');
  await expect(centre).toHaveAttribute('data-v', '59.5');
  const status = panel.getByRole('status', { name: 'Camera preview status' });
  await expect(status).toContainText(/Camera \d+\.\d fps/);
  await expect(status).toContainText(/Confidence \d+ %/);
  await streams();

  // Hide the panel: the client removes the image and closes the debug socket.
  await show.uncheck();
  await expect(panel).toHaveCount(0);
  await expect.poll(stopped, { timeout: 10_000 }).toBe(true);

  // Leave the Coach view: the same applies.
  await show.check();
  await panel.scrollIntoViewIfNeeded();
  await expect(panel.locator('img.camera-preview-image')).toBeVisible();
  await panel.getByLabel('Debug view').selectOption('roi');
  await streams();
  await page.getByRole('tab', { name: 'Live' }).click();
  await expect(page.locator('img.camera-preview-image')).toHaveCount(0);
  await expect.poll(stopped, { timeout: 10_000 }).toBe(true);
});
