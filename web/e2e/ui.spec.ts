/// <reference types="node" />
import { expect, test, type Page } from '@playwright/test';

/**
 * M5 web UI v1 (docs/13): footer, banners and toasts, view settings,
 * shortcuts, last-shot card, distance mode, zoom modes, dashed
 * interpolation, rendering budget, nudge pad, composite and replay
 * (E2E-12, E2E-16, E2E-17). The station stream and session are mocked, so
 * these tests never change the shared station session.
 */

type Shot = {
  number: number;
  t_us: number;
  x_mm: number;
  y_mm: number;
  score_int: number;
  score_tenths: number;
  inner_ten: boolean;
  episode_start_us?: number;
};

const baseSnapshot = {
  session_id: 'ui-fixture',
  status: 'running',
  title: 'UI fixture',
  target_id: 'issf_10m_air_pistol',
  input_mode: 'simulator',
  elapsed_us: 0,
  shots: [] as Shot[],
  zero_x_mm: 0,
  zero_y_mm: 0,
  metric_settings: undefined as object | undefined,
};

interface Mock {
  send: (event: object) => void;
}

async function mockLive(
  page: Page,
  snapshot: Partial<typeof baseSnapshot> = {},
  rows: object[] = [],
): Promise<Mock> {
  const state = { ...baseSnapshot, ...snapshot };
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: state }));
  await page.route('**/api/v1/history/sessions/**', (route) =>
    route.fulfill({ json: { control_ms: 1000, definitions: [], rows } }),
  );
  // The shared station can have sessions of other tests. The mock above does
  // not give their details, so History has no session to open.
  await page.route('**/api/v1/history/sessions', (route) => route.fulfill({ json: [] }));
  await page.route('**/api/v1/settings/trace', (route) => route.fulfill({ json: { outside_hold_ms: 500 } }));
  let send: (event: object) => void = () => {};
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    send = (event) => socket.send(JSON.stringify(event));
    send({ type: 'state', data: state });
    send({ type: 'trace_settings', data: { outside_hold_ms: 500 } });
  });
  return { send: (event) => send(event) };
}

/** 100 Hz aim samples from `fromUs` (index-based seq). */
function aims(mock: Mock, from: number, to: number, position: (index: number) => [number, number]) {
  for (let index = from; index <= to; index++) {
    const [x_mm, y_mm] = position(index);
    mock.send({ type: 'aim', seq: index + 1, t_us: index * 10_000, data: { x_mm, y_mm } });
  }
}

// A test can end while the page still has requests in flight, for example
// after a final reload. Their route handlers then fulfil on a closed page,
// and Playwright reports "Target page, context or browser has been closed"
// after the test body passed. Remove the handlers, then leave the app so
// the mocked WebSocket closes before the page closes.
test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await page.goto('about:blank');
});

const wiggle = (index: number): [number, number] => [Math.sin(index * 0.05) * 6, Math.cos(index * 0.07) * 5];

/**
 * Waits for a stable drawn frame: the smooth zoom (FR-PAR-003, 250 ms) has
 * reached the target zoom, and the frame after it is drawn. A pixel count
 * during the zoom animation uses a smaller scale.
 */
async function zoomSettled(page: Page) {
  await expect
    .poll(() =>
      page.locator('canvas.target-canvas').evaluate(async (element: HTMLCanvasElement) => {
        // Two animation frames let React run the draw effect of the last commit.
        for (let frame = 0; frame < 2; frame++) await new Promise((done) => requestAnimationFrame(done));
        return element.dataset.zoomShown === element.dataset.zoom;
      }),
    )
    .toBe(true);
}

/**
 * The pixels of each colour in the target canvas. The attributes of the
 * canvas change with the render, and the drawing follows in an effect. So
 * the function waits until the zoom ends and the frame of the last render
 * is complete. In the zoom, a short part of the trace can have no pixel of
 * its exact colour.
 */
async function pixelCount(page: Page, colors: string[]) {
  await zoomSettled(page);
  return page.locator('canvas.target-canvas').evaluate((element: HTMLCanvasElement, wanted) => {
    const context = element.getContext('2d');
    if (!context) throw new Error('Missing canvas');
    const pixels = context.getImageData(0, 0, element.width, element.height).data;
    return wanted.map((color) => {
      const rgb = [1, 3, 5].map((offset) => Number.parseInt(color.slice(offset, offset + 2), 16));
      let count = 0;
      for (let index = 0; index < pixels.length; index += 4)
        if (pixels[index] === rgb[0] && pixels[index + 1] === rgb[1] && pixels[index + 2] === rgb[2]) count++;
      return count;
    });
  }, colors);
}

async function openLive(page: Page, viewport = { width: 1440, height: 900 }) {
  await page.setViewportSize(viewport);
  await page.goto('/');
  await page.evaluate(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await page.reload();
  await expect(page.getByRole('heading', { name: 'UI fixture', exact: true })).toBeVisible();
}

test('FR-UI-001 FR-TRK-005 footer shows station health with warning levels', async ({ page }) => {
  let polls = 0;
  await page.route('**/api/v1/diagnostics', async (route) => {
    const real = (await (await route.fetch()).json()) as Record<string, unknown>;
    polls += 1;
    // Tracker: 900 valid samples and 100 lost ones in the aim per poll (90 % < 98 %).
    // The other frames have no target.
    real.camera = {
      selected_device_id: 'cam-a',
      performance: {
        running: true,
        elapsed_s: polls * 2,
        captured: polls * 200,
        processed: polls * 200,
        capture_fps: 100,
        processing_fps: 100,
        preview_fps: 0,
        processing_mean_us: 80_000,
        detections: polls * 200,
        tracker: {
          processed: polls * 3000,
          valid: polls * 900,
          lost_in_aim: polls * 100,
          dropped_frames: polls,
        },
        driver_gaps: 0,
        pipeline_drops: 0,
        decode_errors: 0,
        preview_errors: 0,
        backpressure_drops: 0,
        preview_superseded: 0,
      },
    };
    await route.fulfill({ json: real });
  });
  await page.route('**/api/v1/settings', (route) =>
    route.fulfill({
      json: {
        schema_version: 1,
        selected_device_id: 'cam-a',
        controls: {},
        modes: {
          'cam-a': {
            fourcc: 'MJPG',
            width: 640,
            height: 480,
            interval_numerator: 1,
            interval_denominator: 100,
          },
        },
        calibrations: {
          'cam-a|issf_10m_air_pistol': {
            target_id: 'issf_10m_air_pistol',
            px_per_nominal_mm: 2,
            image_width: 640,
            image_height: 480,
            zero_x_mm: 0,
            zero_y_mm: 0,
            quality_warning: null,
            saved_unix_ms: Date.now() - 20 * 86_400_000,
          },
        },
      },
    }),
  );
  await mockLive(page, { input_mode: 'camera' });
  await openLive(page);
  const footer = page.locator('footer[aria-label="Station status"]');
  await expect(footer.locator('[data-footer="clients"]')).toBeVisible();
  await expect(footer.locator('[data-footer="track"]')).toContainText('90.0%', { timeout: 20_000 });
  await expect(footer.locator('[data-footer="track"]')).toHaveAttribute('data-level', 'warn');
  await expect(footer.locator('[data-footer="cam"]')).toContainText(/\d+\.\d fps/);
  await expect(footer.locator('[data-footer="cam"]')).toHaveAttribute('data-level', 'ok');
  await expect(footer.locator('[data-footer="drop"]')).toHaveAttribute('data-level', 'warn');
  // 80 ms vision time is above `ui.footer.latency_warn_ms` (60 ms).
  await expect(footer.locator('[data-footer="lat"]')).toHaveAttribute('data-level', 'error');
  await expect(footer.locator('[data-footer="cal"]')).toContainText('20 d');
  await expect(footer.locator('[data-footer="cal"]')).toHaveAttribute('data-level', 'warn');
  // The calibration age also shows as a banner (FR-UI-004).
  await expect(page.locator('[data-banner="calibration"]')).toContainText('20 days old');
  // The footer is on every view.
  await page.getByRole('tab', { name: 'Diagnostics' }).click();
  await expect(footer.locator('[data-footer="track"]')).toBeVisible();
});

test('FR-UI-001 simulator tracking quality comes from the live trace', async ({ page }) => {
  const mock = await mockLive(page);
  await openLive(page);
  aims(mock, 0, 100, wiggle);
  const track = page.locator('[data-footer="track"]');
  await expect(track).toContainText('100.0%', { timeout: 5000 });
  await expect(track).toHaveAttribute('data-level', 'ok');
});

test('FR-UI-004 a station clock that differs shows a banner', async ({ page }) => {
  const DAY_MS = 24 * 3600 * 1000;
  let shift_ms = -3 * DAY_MS;
  await page.route('**/api/v1/diagnostics', async (route) => {
    const real = (await (await route.fetch()).json()) as { generated_unix_ms: number };
    await route.fulfill({ json: { ...real, generated_unix_ms: real.generated_unix_ms + shift_ms } });
  });
  await mockLive(page);
  await openLive(page);
  const clock = page.locator('[data-banner="clock"]');
  await expect(clock).toContainText('3 days behind the clock of this device');
  // The clock is correct again: the banner goes away.
  shift_ms = 0;
  await expect(clock).toHaveCount(0);
});

test('FR-UI-004 NFR-REL-011 banners and toasts for version, storage and rejected triggers', async ({
  page,
}) => {
  let problem: string | null = 'disk full';
  await page.route('**/api/v1/diagnostics', async (route) => {
    const real = (await (await route.fetch()).json()) as {
      station: { core_version: string };
      history: Record<string, unknown>;
    };
    real.station.core_version = '9.9.9';
    real.history = {
      ...real.history,
      available: true,
      errors: 2,
      last_error: 'disk full',
      problem,
      queued: 0,
    };
    await route.fulfill({ json: real });
  });
  const mock = await mockLive(page);
  await openLive(page);
  const version = page.locator('[data-banner="version"]');
  await expect(version).toContainText('station runs 9.9.9');
  await expect(page.locator('[data-banner="storage"]')).toContainText('disk full');
  await expect(page.locator('[data-footer="rec"]')).toHaveAttribute('data-level', 'error');
  await version.getByRole('button', { name: 'Hide warning' }).click();
  await expect(version).toHaveCount(0);
  await expect(page.locator('[data-banner="storage"]')).toBeVisible();
  // The writes work again: the banner goes away.
  problem = null;
  await expect(page.locator('[data-banner="storage"]')).toHaveCount(0);
  await expect(page.locator('[data-footer="rec"]')).toHaveAttribute('data-level', 'ok');
  mock.send({
    type: 'trigger',
    seq: 1,
    t_us: 1000,
    data: { accepted: false, reason: 'Target not visible at trigger', level_dbfs: -12.5 },
  });
  const toast = page.getByRole('status', { name: 'Rejected shot trigger' });
  await expect(toast).toContainText('Target not visible at trigger');
  await toast.getByRole('button', { name: 'Dismiss message' }).click();
  await expect(toast).toHaveCount(0);
  // Without a session, a sound is not a rejected shot. The second message
  // shows that the page has read the first one.
  const rejected = (reason_code: string, reason: string) => ({
    type: 'trigger',
    seq: 2,
    t_us: 2000,
    data: { accepted: false, reason_code, reason },
  });
  mock.send(rejected('no_session', 'No running session'));
  mock.send({ ...rejected('refractory', 'Too early'), seq: 3 });
  await expect(toast).toContainText('Too early');
  mock.send({ ...rejected('no_session', 'No running session'), seq: 4 });
  await toast.getByRole('button', { name: 'Dismiss message' }).click();
  await expect(toast).toHaveCount(0);
  // A session that waits for Start: the user fired and must know why it does not count.
  mock.send({ type: 'state', data: { ...baseSnapshot, status: 'created' } });
  await expect(page.getByText('CREATED', { exact: true })).toBeVisible();
  mock.send({ ...rejected('no_session', 'No running session'), seq: 5 });
  await expect(toast).toContainText('No running session');
  // Two errors with the same text are two events: each one gives a toast.
  const failed = page.getByRole('alert', { name: 'Station message' });
  for (const seq of [6, 7]) {
    mock.send({ type: 'error', seq, data: { message: 'disk full again' } });
    await expect(failed).toContainText('disk full again');
    await failed.getByRole('button', { name: 'Dismiss message' }).click();
    await expect(failed).toHaveCount(0);
  }
});

test('FR-UI-002 view settings are per client under oosst.v1.view.*', async ({ page }) => {
  await mockLive(page);
  await openLive(page);
  await page.getByLabel('Zoom mode').selectOption('fit_9');
  await page.getByLabel('Group', { exact: true }).check();
  await page.getByRole('button', { name: 'Distance mode' }).click();
  await page.getByRole('button', { name: 'Distance mode' }).click();
  await page.locator('.display-options > summary').click();
  await page.getByLabel('Interpolated pieces').selectOption('solid');
  await page.locator('.display-options > summary').click();
  const stored = await page.evaluate(() => ({ ...localStorage }));
  // The stream client id is a protocol identity, not a view setting.
  for (const key of Object.keys(stored).filter((item) => item !== 'oosst.v1.client_id'))
    expect(key.startsWith('oosst.v1.view.')).toBe(true);
  expect(stored['oosst.v1.view.live.zoom_mode']).toBe('fit_9');
  expect(stored['oosst.v1.view.live.group_overlay_on']).toBe('true');
  expect(stored['oosst.v1.view.live.distance_mode']).toBe('false');
  expect(stored['oosst.v1.view.live.show_interpolated']).toBe('solid');
  await page.reload();
  await expect(page.getByLabel('Zoom mode')).toHaveValue('fit_9');
  await expect(page.locator('canvas.target-canvas')).toHaveAttribute('data-interpolated-style', 'solid');
  // Invalid stored values fall back to the schema default.
  await page.evaluate(() => localStorage.setItem('oosst.v1.view.live.zoom_mode', 'nonsense'));
  await page.reload();
  await expect(page.getByLabel('Zoom mode')).toHaveValue('fit_black');
});

test('FR-UI-003 FR-PAR-003 NFR-USA-003 shortcuts, help overlay and rebinding', async ({ page }) => {
  await mockLive(page);
  await openLive(page);
  const canvas = page.locator('canvas.target-canvas');
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'fit_black');
  // A ring key has no effect before the target definition is loaded. Until then the zoom is 1.
  await expect(canvas).not.toHaveAttribute('data-zoom', '1');
  // 0 = ring 10, 9 = ring 9 (conventional keys).
  await page.keyboard.press('0');
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'manual');
  const ring10 = Number(await canvas.getAttribute('data-zoom'));
  await page.keyboard.press('9');
  // The canvas gets the new zoom with the next render, not in the key press.
  await expect.poll(async () => Number(await canvas.getAttribute('data-zoom'))).toBeLessThan(ring10);
  await page.keyboard.press('Escape');
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'fit_black');
  await page.keyboard.press('z');
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'fit_9');
  await page.keyboard.press('g');
  await expect(canvas).toHaveAttribute('data-group-overlay', /mpi/);
  // Without custom intervals, C goes from the OOSST default to the speed mode.
  await page.keyboard.press('c');
  await expect(page.getByLabel('Trace colours')).toHaveValue('speed');
  await page.keyboard.press('s');
  await expect(canvas).toHaveAttribute('data-shot-scope', /series|session/);
  await page.keyboard.press('Shift+?');
  const help = page.getByRole('dialog', { name: 'Keyboard shortcuts' });
  await expect(help).toBeVisible();
  await expect(help.locator('[data-action="replay"] kbd')).toHaveText('Space');
  await help.getByRole('button', { name: 'Change shortcut: Cycle zoom modes' }).click();
  await page.keyboard.press('x');
  await expect(help.locator('[data-action="zoom_cycle"] kbd')).toHaveText('X');
  await page.keyboard.press('Escape');
  await expect(help).toHaveCount(0);
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.ui.shortcuts'))).toContain('"X"');
  await page.keyboard.press('x');
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'auto');
  await page.keyboard.press('z');
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'auto');
  await page.getByRole('button', { name: 'Keyboard shortcuts' }).click();
  await help.getByRole('button', { name: 'Reset defaults' }).click();
  await expect(help.locator('[data-action="zoom_cycle"] kbd')).toHaveText('Z');
  await help.getByRole('button', { name: 'Close shortcuts' }).click();
  // Typing in a field does not trigger shortcuts.
  await page.locator('.display-options > summary').click();
  await page.getByLabel('Max trace length (s)').fill('2');
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'auto');
});

test('FR-UI-003 F11 toggles full screen and the help overlay lists it', async ({ page }) => {
  await mockLive(page);
  await openLive(page);
  const fullscreen = () => page.evaluate(() => document.fullscreenElement !== null);
  expect(await fullscreen()).toBe(false);
  await page.keyboard.press('F11');
  await expect.poll(fullscreen).toBe(true);
  await page.keyboard.press('F11');
  await expect.poll(fullscreen).toBe(false);
  await page.getByRole('button', { name: 'Keyboard shortcuts' }).click();
  const help = page.getByRole('dialog', { name: 'Keyboard shortcuts' });
  const row = help.locator('[data-action="fullscreen"]');
  await expect(row).toContainText('Full screen');
  await expect(row.locator('kbd')).toHaveText('F11');
  // Ctrl+P opens the PDF report in History (docs/13 §5.1).
  await expect(help.locator('[data-action="print_report"] kbd')).toHaveText('Ctrl+P');
});

test('FR-LIVE-001 FR-PAR-003 zoom modes, auto zoom and double-click on a ring', async ({ page }) => {
  const mock = await mockLive(page);
  await openLive(page);
  const canvas = page.locator('canvas.target-canvas');
  const zoomOf = async () => Number(await canvas.getAttribute('data-zoom'));
  await page.getByLabel('Zoom mode').selectOption('fit_card');
  const card = await zoomOf();
  await page.getByLabel('Zoom mode').selectOption('fit_scoring');
  expect(await zoomOf()).toBe(1);
  await page.getByLabel('Zoom mode').selectOption('fit_black');
  const black = await zoomOf();
  expect(card).toBeLessThan(1);
  expect(black).toBeGreaterThan(2);
  // Auto follows the trace: a tight hold zooms in, a wide one zooms out.
  await page.getByLabel('Zoom mode').selectOption('auto');
  aims(mock, 0, 100, (index) => [Math.sin(index) * 1.5, Math.cos(index) * 1.5]);
  await expect.poll(zoomOf).toBeGreaterThan(black);
  aims(mock, 101, 200, (index) => [Math.sin(index) * 60, Math.cos(index) * 60]);
  await expect.poll(zoomOf).toBeLessThan(1.5);
  // Double-click on the centre zooms to ring 10; outside the rings resets.
  await page.getByLabel('Zoom mode').selectOption('fit_scoring');
  // The smooth zoom must end first: during it, the corner can be on ring 1.
  await expect(canvas).toHaveAttribute('data-zoom-shown', '1');
  const box = await canvas.boundingBox();
  if (!box) throw new Error('canvas');
  await canvas.dblclick({ position: { x: 3, y: 3 } });
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'fit_scoring');
  await canvas.dblclick({ position: { x: box.width / 2, y: box.height / 2 } });
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'manual');
  expect(await zoomOf()).toBeGreaterThan(10);
});

test('FR-LIVE-001 FR-PAR-003 rubber-band zoom and smooth zoom', async ({ page }) => {
  await mockLive(page);
  await openLive(page);
  const canvas = page.locator('canvas.target-canvas');
  const attribute = async (name: string) => Number(await canvas.getAttribute(name));
  await page.getByLabel('Zoom mode').selectOption('fit_scoring');
  await expect(canvas).toHaveAttribute('data-zoom-shown', '1');
  // Record each zoom that the canvas shows.
  const record = () =>
    canvas.evaluate((element) => {
      const seen: number[] = [];
      const holder = window as unknown as { zoomSeen: number[]; zoomObserver?: MutationObserver };
      holder.zoomObserver?.disconnect();
      holder.zoomSeen = seen;
      holder.zoomObserver = new MutationObserver(() =>
        seen.push(Number(element.getAttribute('data-zoom-shown'))),
      );
      holder.zoomObserver.observe(element, { attributes: true, attributeFilter: ['data-zoom-shown'] });
    });
  const seen = () => page.evaluate(() => (window as unknown as { zoomSeen: number[] }).zoomSeen);
  const between = (values: number[], low: number, high: number) =>
    values.filter((value) => value > Math.min(low, high) + 0.01 && value < Math.max(low, high) - 0.01);

  // Shift + drag a rectangle of a quarter of the canvas width. Its centre is
  // 200 logical units right of and below the canvas centre (800 units wide).
  await record();
  const box = await canvas.boundingBox();
  if (!box) throw new Error('canvas');
  const x0 = box.x + box.width * (5 / 8);
  const y0 = box.y + box.height * (5 / 8);
  await page.keyboard.down('Shift');
  await page.mouse.move(x0, y0);
  await page.mouse.down();
  await page.mouse.move(x0 + box.width / 8, y0 + box.height / 8, { steps: 4 });
  await expect(page.locator('.rubber-band')).toBeVisible();
  await page.mouse.move(x0 + box.width / 4, y0 + box.height / 4, { steps: 4 });
  await page.mouse.up();
  await page.keyboard.up('Shift');
  await expect(page.locator('.rubber-band')).toHaveCount(0);
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'manual');
  // The view zooms 4 times, and the rectangle centre moves to the canvas centre.
  const zoomed = await attribute('data-zoom');
  expect(zoomed).toBeCloseTo(4, 1);
  for (const name of ['data-pan-x', 'data-pan-y']) {
    expect(await attribute(name)).toBeGreaterThan(-816);
    expect(await attribute(name)).toBeLessThan(-784);
  }
  // Smooth zoom: the canvas shows zooms between the old and the new zoom.
  await expect(canvas).toHaveAttribute('data-zoom-shown', String(zoomed));
  expect(between(await seen(), 1, zoomed).length).toBeGreaterThan(0);

  // A drag without Shift pans and does not zoom.
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 20, box.y + box.height / 2 + 10);
  await page.mouse.up();
  await expect.poll(() => attribute('data-pan-x')).toBeGreaterThan(-784);
  expect(await attribute('data-zoom')).toBe(zoomed);
  await expect(page.locator('.rubber-band')).toHaveCount(0);

  // A double-click on the background resets the zoom with a smooth zoom.
  await record();
  await canvas.dblclick({ position: { x: box.width - 4, y: box.height - 4 } });
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'fit_scoring');
  await expect(canvas).toHaveAttribute('data-pan-x', '0');
  await expect(canvas).toHaveAttribute('data-zoom-shown', '1');
  expect(between(await seen(), 1, zoomed).length).toBeGreaterThan(0);

  // With reduced motion, the zoom changes in one step.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await record();
  await page.keyboard.press('0');
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'manual');
  const ring10 = await attribute('data-zoom');
  await expect(canvas).toHaveAttribute('data-zoom-shown', String(ring10));
  expect(await seen()).toEqual([ring10]);
  await page.emulateMedia({ reducedMotion: 'no-preference' });

  // The smooth zoom option is a view setting of this browser.
  await page.locator('.display-options > summary').click();
  const smooth = page.getByLabel('Smooth zoom', { exact: true });
  await expect(smooth).toBeChecked();
  await smooth.uncheck();
  await page.locator('.display-options > summary').click();
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.live.smooth_zoom'))).toBe('false');
  await record();
  await page.keyboard.press('Escape');
  await expect(canvas).toHaveAttribute('data-zoom-mode', 'fit_scoring');
  await expect(canvas).toHaveAttribute('data-zoom-shown', '1');
  expect(await seen()).toEqual([1]);
  await page.reload();
  await page.locator('.display-options > summary').click();
  await expect(page.getByLabel('Smooth zoom', { exact: true })).not.toBeChecked();
  await page.locator('.display-options > summary').click();

  // The help overlay lists the mouse gesture.
  await page.keyboard.press('?');
  await expect(page.getByRole('table', { name: 'Mouse and touch' })).toContainText('Shift + drag');
});

test('FR-LIVE-002 FR-DET-010 interpolated segments are dashed, solid or hidden', async ({ page }) => {
  const mock = await mockLive(page);
  await openLive(page);
  await page.getByLabel('Zoom mode').selectOption('fit_black');
  const canvas = page.locator('canvas.target-canvas');
  // The test counts the pixels with exactly the trace colour. At some canvas
  // sizes no pixel has it, so the test uses one size on each platform (owner
  // decision 2026-12-24). The sizes from 586 px to 591 px give clear counts.
  await page.addStyleTag({ content: '.target-canvas { width: 589px !important; }' });
  await expect(canvas).toHaveJSProperty('width', 589);
  // 10 ms samples with one missing sample (within `trace.interp_max_ms`).
  // One sample at the normal interval carries the station flag
  // `INTERP_JOIN` (bit 12, FR-DET-010), so its join is interpolated too.
  let t = 0;
  for (let index = 0; index < 80; index++) {
    t += index % 8 === 7 ? 20_000 : 10_000;
    const flags = index === 3 ? 0x1001 : undefined;
    mock.send({ type: 'aim', seq: index + 1, t_us: t, data: { x_mm: -24 + t / 16_000, y_mm: 4, flags } });
  }
  await expect(canvas).toHaveAttribute('data-trace-points', '80');
  await expect(canvas).toHaveAttribute('data-interpolated-segments', '11');
  await zoomSettled(page);
  const green = '#29a34a';
  const [dashed] = await pixelCount(page, [green]);
  await page.locator('.display-options > summary').click();
  await page.getByLabel('Interpolated pieces').selectOption('solid');
  await expect(canvas).toHaveAttribute('data-interpolated-style', 'solid');
  // The attribute changes before the drawn frame.
  const [solid] = await pixelCount(page, [green]);
  await page.getByLabel('Interpolated pieces').selectOption('hidden');
  await expect(canvas).toHaveAttribute('data-interpolated-style', 'hidden');
  const [hidden] = await pixelCount(page, [green]);
  expect(solid).toBeGreaterThan(dashed);
  expect(dashed).toBeGreaterThan(hidden);
});

test('FR-MET-002 the live metrics use the metric settings of the session', async ({ page }) => {
  const settings = (s2_window_ms: number) => ({ metrics: { s2_window_ms }, trace: { trace_gap_ms: 1500 } });
  const mock = await mockLive(page, { metric_settings: settings(500) });
  await openLive(page);
  // MV19: still up to -400 ms, then 10 mm/s along x.
  const position = (index: number): [number, number] => [Math.max(0, index - 160) * 0.1, 0];
  aims(mock, 0, 200, position);
  const s2 = page.locator('.live-tiles [data-metric="s2"]');
  await expect(s2).toHaveText(/^8\.0/);
  // The next session has another window.
  const next = { ...baseSnapshot, session_id: 'next-session', metric_settings: settings(250) };
  mock.send({ type: 'state', data: next });
  aims(mock, 201, 401, (index) => position(index - 201));
  await expect(s2).toHaveText(/^10\.0/);
});

test('FR-UI-007 the time labels of the Live graphs are whole', async ({ page }) => {
  const mock = await mockLive(page);
  await openLive(page);
  aims(mock, 0, 300, wiggle);
  const canvases = page.locator('.live-graphs canvas');
  await expect(canvases).toHaveCount(2);
  // A label that the canvas cuts leaves pixels in the last row or column.
  const edges = () =>
    canvases.evaluateAll((items) =>
      items.map((item) => {
        const canvas = item as HTMLCanvasElement;
        const context = canvas.getContext('2d')!;
        const used = (x: number, y: number, width: number, height: number) =>
          context.getImageData(x, y, width, height).data.some((value, index) => index % 4 === 3 && value > 0);
        return {
          drawn: used(0, 0, canvas.width, canvas.height),
          bottom: used(0, canvas.height - 1, canvas.width, 1),
          right: used(canvas.width - 1, 0, 1, canvas.height),
        };
      }),
    );
  const whole = { drawn: true, bottom: false, right: false };
  await expect.poll(edges).toEqual([whole, whole]);
});

test('FR-UI-007 the metric tiles show long values on each screen size', async ({ page }) => {
  const mock = await mockLive(page);
  await openLive(page);
  // A fast movement to and fro over 60 mm: the speed has three digits.
  aims(mock, 0, 300, (index) => [Math.abs(((index * 1.3) % 120) - 60) - 30, 0]);
  await expect(page.locator('.live-tiles [data-metric="s2"]')).toHaveText(/^1\d\d\.\d/);
  for (const width of [1366, 1180, 1024, 768, 390, 375]) {
    await page.setViewportSize({ width, height: 900 });
    // The text can use the padding of the tile, but it stays inside the border.
    const outside = await page.locator('.live-tile').evaluateAll((tiles) =>
      tiles.flatMap((tile) => {
        const range = document.createRange();
        range.selectNodeContents(tile.querySelector('dd')!);
        return range.getBoundingClientRect().right > tile.getBoundingClientRect().right - 1
          ? [tile.textContent]
          : [];
      }),
    );
    expect(outside, `${width} px`).toEqual([]);
  }
});

test('FR-UI-006 the Live graphs change their colours with the theme', async ({ page }) => {
  const mock = await mockLive(page);
  await openLive(page);
  aims(mock, 0, 300, wiggle);
  const graph = page.locator('.live-graphs canvas').first();
  // The pixels of the distance line with the exact colour of the legend.
  const legendPixels = () =>
    graph.evaluate((item) => {
      const canvas = item as HTMLCanvasElement;
      const key = getComputedStyle(document.querySelector('.key-distance')!).backgroundColor;
      const [r, g, b] = key.match(/\d+/g)!.map(Number);
      const { data } = canvas.getContext('2d')!.getImageData(0, 0, canvas.width, canvas.height);
      let count = 0;
      for (let i = 0; i < data.length; i += 4)
        if (data[i] === r && data[i + 1] === g && data[i + 2] === b && data[i + 3] === 255) count += 1;
      return count;
    });
  await expect.poll(legendPixels).toBeGreaterThan(20);
  await page.getByLabel('Theme').selectOption('light');
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light');
  await expect.poll(legendPixels).toBeGreaterThan(20);
});

test('NFR-PERF-005 live target drawing stays within 4 ms per frame', async ({ page }) => {
  const mock = await mockLive(page);
  await openLive(page);
  await page.evaluate(() => {
    (window as unknown as { __oosstRender?: unknown }).__oosstRender = undefined;
  });
  // 4 s of 100 Hz aim, streamed in real time.
  for (let index = 0; index < 400; index += 2) {
    aims(mock, index, index + 1, wiggle);
    await page.waitForTimeout(16);
  }
  await expect(page.locator('canvas.target-canvas')).toHaveAttribute('data-trace-points', '400');
  const stats = await page.evaluate(() => {
    const render = (
      window as unknown as { __oosstRender: { draw_ms: number[]; incremental: number; full: number } }
    ).__oosstRender;
    const sorted = [...render.draw_ms].sort((a, b) => a - b);
    return {
      frames: sorted.length,
      p95: sorted[Math.floor(sorted.length * 0.95)],
      incremental: render.incremental,
      full: render.full,
    };
  });
  test.info().annotations.push({ type: 'render', description: JSON.stringify(stats) });
  expect(stats.frames).toBeGreaterThan(50);
  // The trace layer appends: most frames do not redraw the whole trace.
  expect(stats.incremental).toBeGreaterThan(stats.full);
  expect(stats.p95).toBeLessThanOrEqual(4);
});

test('FR-LIVE-003 FR-SCO-010 last-shot card, series strip, Classic columns and score mode', async ({
  page,
}) => {
  const shots: Shot[] = [
    { number: 1, t_us: 4_000_000, x_mm: 3, y_mm: 0, score_int: 10, score_tenths: 104, inner_ten: false },
    { number: 2, t_us: 9_000_000, x_mm: -2, y_mm: -2, score_int: 10, score_tenths: 106, inner_ten: true },
  ];
  await mockLive(page, { shots }, [
    {
      number: 2,
      metrics: { aiming_time_s: 4.2, p10_0: 88, s1_mm_s: 12.5, da_mm: 2.83, low_coverage: false },
    },
  ]);
  await openLive(page);
  const card = page.getByRole('region', { name: 'Last shot and series' });
  await expect(card.locator('.last-shot-score')).toHaveText('10.6');
  await expect(card.locator('.x-badge')).toBeVisible();
  await expect(card.locator('.last-shot-direction')).toContainText('↙');
  await expect(card.locator('.last-shot-direction')).toContainText('8h');
  await expect(card.locator('[data-metric="aiming_time_s"]')).toHaveText('4.20');
  await expect(card.locator('.series-dot:not(.empty)')).toHaveCount(2);
  await expect(card.locator('[data-total="series"]')).toHaveText('21.0');
  await expect(card.locator('[data-total="inner"]')).toHaveText('1');
  const headers = page.locator('.shots-section thead th[data-column]');
  await expect(headers).toHaveText(['No.', 'D', 'R', 'Ts', '10.0%', '10a0%', 'S1mm/s', 'S2mm/s', 'DAmm']);
  await expect(page.locator('.shots-section tbody tr').first().locator('td').nth(1)).toHaveText('↙');
  await page.getByLabel('Shot table columns').first().click();
  await page.getByRole('group', { name: 'Visible columns' }).getByLabel(/^X/).check();
  await expect(page.locator('.shots-section thead th[data-column="x"]')).toBeVisible();
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.live.columns'))).toContain('"x"');
  await page
    .getByRole('group', { name: 'Visible columns' })
    .getByRole('button', { name: 'Classic columns' })
    .click();
  await expect(page.locator('.shots-section thead th[data-column="x"]')).toHaveCount(0);
  // The footer of a wide screen does not cover the last column of the menu.
  await page.setViewportSize({ width: 1366, height: 900 });
  await page.goto('/coach');
  await page.getByLabel('Shot table columns').first().click();
  const columns = page.getByRole('group', { name: 'Visible columns' });
  await columns.getByRole('checkbox').last().click({ trial: true });
  const menu = (await columns.boundingBox())!;
  const footer = (await page.locator('.status-footer').boundingBox())!;
  expect(menu.y + menu.height).toBeLessThanOrEqual(footer.y);
  await openLive(page);
  // D toggles integer scores.
  await page.locator('body').click({ position: { x: 5, y: 300 } });
  await page.keyboard.press('d');
  await expect(card.locator('.last-shot-score')).toHaveText('10');
  await expect(card.locator('[data-total="series"]')).toHaveText('20');
});

test('FR-LIVE-003 the series strip shows each dot of a long series inside the panel', async ({ page }) => {
  // The sighters of a final are one series without a limit (docs/12 §5).
  const shots: Shot[] = Array.from({ length: 40 }, (_, index) => ({
    number: index + 1,
    display_number: index + 1,
    t_us: 4_000_000 * (index + 1),
    x_mm: 3,
    y_mm: 0,
    score_int: 10,
    score_tenths: 104,
    inner_ten: false,
    kind: 'sighter',
    run: 1,
    series_index: 1,
  }));
  await mockLive(page, { shots });
  for (const [width, height] of [
    [1366, 768],
    [820, 1180],
    [390, 844],
  ]) {
    await openLive(page, { width, height });
    const strip = page.locator('.series-strip');
    await expect(strip.locator('.series-dot')).toHaveCount(40);
    const outside = await strip.evaluate((element) => {
      const right = element.getBoundingClientRect().right;
      return [...element.querySelectorAll('.series-dot')].filter(
        (dot) => dot.getBoundingClientRect().right > right + 0.5,
      ).length;
    });
    expect(outside, `${width} px`).toBe(0);
  }
});

test('FR-SES-004 FR-UI-009 the undo button of a discarded session is a button with one line of text', async ({
  page,
}) => {
  await mockLive(page, {
    status: 'discarded',
    now_us: 20_000_000,
    discard_at_us: 30_000_000,
    actions: { discard_undo: true },
  });
  for (const [width, height] of [
    [1366, 768],
    [390, 844],
  ]) {
    await openLive(page, { width, height });
    const undo = page
      .getByRole('status', { name: 'Session discarded' })
      .getByRole('button', { name: 'Undo discard' });
    await expect(undo).toHaveCSS('border-top-width', '1px');
    const text = await undo.evaluate((button) => {
      const range = document.createRange();
      range.selectNodeContents(button);
      const [box, label] = [button.getBoundingClientRect(), range.getBoundingClientRect()];
      return { inside: label.left >= box.left && label.right <= box.right, height: label.height };
    });
    expect(text.inside, `${width} px`).toBe(true);
    expect(text.height, `${width} px`).toBeLessThan(24);
  }
});

test('FR-LIVE-004 NFR-USA-002 distance mode shows the large score, series total and timer', async ({
  page,
}) => {
  const shots: Shot[] = [
    { number: 1, t_us: 4_000_000, x_mm: 1, y_mm: 1, score_int: 10, score_tenths: 105, inner_ten: true },
  ];
  await mockLive(page, { shots, elapsed_us: 65_000_000 });
  await openLive(page, { width: 1600, height: 900 });
  await page.keyboard.press('F2');
  const panel = page.getByRole('region', { name: 'Distance view' });
  await expect(panel.locator('.distance-score')).toContainText('10.5');
  const size = await panel
    .locator('.distance-score')
    .evaluate((element) => parseFloat(getComputedStyle(element).fontSize));
  expect(size).toBeGreaterThanOrEqual(72);
  await expect(panel).toContainText('01:05');
  // The target canvas takes at least 60 % of the screen width.
  const canvas = await page.locator('.target-stage').boundingBox();
  expect(canvas!.width / 1600).toBeGreaterThanOrEqual(0.6);
  expect(await page.evaluate(() => document.documentElement.scrollHeight <= window.innerHeight)).toBe(true);
  await page.getByRole('button', { name: 'Distance mode' }).click();
  await expect(panel).toHaveCount(0);
});

test('FR-UI-003 Alt+N opens the new session form and Ctrl+O opens History', async ({ page }) => {
  await mockLive(page, { status: 'ended' });
  await openLive(page);
  await page.locator('body').click({ position: { x: 5, y: 300 } });
  await page.keyboard.press('Control+O');
  await expect(page.getByRole('tab', { name: 'History' })).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Alt+N');
  await expect(page.getByRole('tab', { name: 'Live' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('form', { name: 'New session' })).toBeVisible();
});

test('FR-LIVE-007 FR-CAL-012 FR-PAR-012 nudge pad sends steps, scope and numeric zero', async ({ page }) => {
  const shots: Shot[] = [
    { number: 1, t_us: 4_000_000, x_mm: 1, y_mm: 1, score_int: 10, score_tenths: 105, inner_ten: true },
  ];
  await mockLive(page, { shots });
  const requests: { change: Record<string, unknown>; scope: string }[] = [];
  let zero = { x: 0, y: 0 };
  await page.route('**/api/v1/session/zero', async (route) => {
    const body = route.request().postDataJSON() as { change: Record<string, unknown>; scope: string };
    requests.push(body);
    const step = Number(body.change.step_mm ?? 0);
    const next =
      body.change.kind === 'set'
        ? { x: Number(body.change.x_mm), y: Number(body.change.y_mm) }
        : {
            x:
              zero.x +
              (body.change.direction === 'right' ? step : body.change.direction === 'left' ? -step : 0),
            y:
              zero.y + (body.change.direction === 'up' ? step : body.change.direction === 'down' ? -step : 0),
          };
    const correction = {
      dx_mm: next.x - zero.x,
      dy_mm: next.y - zero.y,
      zero_x_mm: next.x,
      zero_y_mm: next.y,
      // The station flags a change beyond the ring-8 radius (FR-PAR-012); 10 mm here.
      large: Math.hypot(next.x - zero.x, next.y - zero.y) > 10,
    };
    zero = next;
    await route.fulfill({
      json: { correction, session: { ...baseSnapshot, shots, zero_x_mm: next.x, zero_y_mm: next.y } },
    });
  });
  await openLive(page);
  await page.keyboard.press('k');
  const pad = page.getByRole('region', { name: 'Calibration nudge pad' });
  await expect(pad).toBeVisible();
  await pad.getByRole('button', { name: 'Nudge up' }).click();
  await expect(pad.getByLabel('Current zero')).toHaveText('0.00 / 0.50 mm');
  expect(requests[0]).toEqual({
    change: { kind: 'nudge', direction: 'up', step_mm: 0.5 },
    scope: 'from_now',
  });
  await pad.getByLabel('Nudge step').selectOption('2');
  await pad.getByLabel('Zero change scope').selectOption('series');
  await page.locator('body').click({ position: { x: 5, y: 300 } });
  await page.keyboard.press('Shift+ArrowRight');
  await expect(pad.getByLabel('Current zero')).toHaveText('2.00 / 0.50 mm');
  expect(requests[1]).toEqual({ change: { kind: 'nudge', direction: 'right', step_mm: 2 }, scope: 'series' });
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.calibration.nudge_step_mm'))).toBe(
    '2',
  );
  await pad.getByLabel('Zero X (mm)').fill('-1.25');
  await pad.getByLabel('Zero Y (mm)').fill('3');
  await pad.getByRole('button', { name: 'Set zero' }).click();
  await expect(pad.getByLabel('Current zero')).toHaveText('-1.25 / 3.00 mm');
  expect(requests[2].change).toEqual({ kind: 'set', x_mm: -1.25, y_mm: 3 });
  await expect(page.getByRole('status', { name: 'Zero changed' })).toContainText('-1.25');
  // An empty field is no zero: the browser marks it, and nothing goes to the station.
  await pad.getByLabel('Zero X (mm)').fill('');
  await pad.getByRole('button', { name: 'Set zero' }).click();
  await expect(pad.getByLabel('Zero X (mm)')).toBeFocused();
  await expect(pad.getByLabel('Zero X (mm)')).toHaveJSProperty('validity.valueMissing', true);
  expect(requests).toHaveLength(3);
  // FR-PAR-012: a change beyond the ring-8 radius warns that the mount can have moved.
  await pad.getByLabel('Zero X (mm)').fill('20');
  await pad.getByLabel('Zero Y (mm)').fill('3');
  await pad.getByRole('button', { name: 'Set zero' }).click();
  await expect(page.getByRole('status', { name: 'Zero changed' })).toContainText(
    'Large zero change (21.3 mm). The camera mount may have moved. Run the calibration wizard again.',
  );
  await pad.getByRole('button', { name: 'Close nudge pad' }).click();
  await expect(pad).toHaveCount(0);
});

test('FR-COACH-003 composite scopes, group overlays and centre on MPI', async ({ page }) => {
  const positions: [number, number][] = [
    [0, 0],
    [4, 0],
    [0, 3],
    [-5, -1],
    [2, 2],
    [10, 10],
    [11, 9],
  ];
  const shots: Shot[] = positions.map(([x_mm, y_mm], index) => ({
    number: index + 1,
    t_us: (index + 1) * 10_000_000,
    x_mm,
    y_mm,
    score_int: 10,
    score_tenths: 100,
    inner_ten: false,
  }));
  await mockLive(page, { shots });
  await openLive(page);
  // The composite is a panel of the Coach view (Wide preset), not a Live side tab.
  await page.getByRole('tab', { name: 'Coach' }).click();
  await page.getByLabel('Layout preset').selectOption('wide');
  const composite = page.locator('[data-panel="composite"]').getByRole('region', { name: 'Composite' });
  const canvas = composite.getByLabel('Composite target with group overlays');
  await composite.getByLabel('Composite scope').selectOption('session');
  await expect(canvas).toHaveAttribute('data-shots', '7');
  // ES: shot 4 (-5, -1) to shot 7 (11, 9).
  await expect(canvas).toHaveAttribute('data-es-pair', '3,6');
  await expect(composite.locator('[data-stat="es"]')).toHaveText(Math.hypot(16, 10).toFixed(1));
  await expect(canvas).toHaveAttribute('data-overlays', 'enclosing_circle,mpi');
  await composite.getByLabel('Extreme spread').check();
  await composite.getByLabel('R50').check();
  await expect(canvas).toHaveAttribute('data-overlays', 'enclosing_circle,extreme_spread,mpi,r50');
  await composite.getByLabel('Composite scope').selectOption('custom');
  await expect(canvas).toHaveAttribute('data-shots', '0');
  await composite.getByRole('button', { name: '1', exact: true }).click();
  await composite.getByRole('button', { name: '2', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-shots', '2');
  await expect(composite.locator('[data-stat="mec"]')).toHaveText('4.0');
  // "Centre on MPI" moves only the drawing: the MPI (2, 0) is drawn at the centre.
  await composite.getByLabel('Centre on MPI').check();
  await expect(canvas).toHaveAttribute('data-center-mpi', 'true');
  await expect(canvas).toHaveAttribute('data-mpi-x', '2');
  await expect(canvas).toHaveAttribute('data-shown-mpi-x', '0');
  await expect(composite.locator('[data-stat="mec"]')).toHaveText('4.0');
  await composite.getByLabel('Centre on MPI').uncheck();
  await expect(canvas).toHaveAttribute('data-center-mpi', 'false');
  await composite.getByLabel('Composite scope').selectOption('series');
  await expect(canvas).toHaveAttribute('data-shots', '7');
  // The G key draws the same overlay set on the live target.
  await page.getByRole('tab', { name: 'Live' }).click();
  await expect(page.locator('canvas.target-canvas')).toHaveAttribute('data-group-overlay', '');
  await page.keyboard.press('g');
  await expect(page.locator('canvas.target-canvas')).toHaveAttribute(
    'data-group-overlay',
    'enclosing_circle,extreme_spread,mpi,r50',
  );
});

test('FR-COACH-003 no composite tab in the Live view', async ({ page }) => {
  await mockLive(page);
  await openLive(page);
  const panels = page.getByRole('tablist', { name: 'Session panels' });
  await expect(panels.getByRole('tab')).toHaveText([/^Shots/, 'Statistics', 'Session graphs']);
  await expect(page.getByRole('tab', { name: 'Composite' })).toHaveCount(0);
  await expect(page.getByRole('region', { name: 'Composite' })).toHaveCount(0);
  // The G key still shows the group overlay on the live target.
  const canvas = page.locator('canvas.target-canvas');
  await expect(canvas).toHaveAttribute('data-group-overlay', '');
  await page.keyboard.press('g');
  await expect(canvas).toHaveAttribute('data-group-overlay', /mpi/);
  await page.keyboard.press('g');
  await expect(canvas).toHaveAttribute('data-group-overlay', '');
  // The Group checkbox of the target toolbar stays.
  await page.getByLabel('Group', { exact: true }).check();
  await expect(canvas).toHaveAttribute('data-group-overlay', /mpi/);
  await page.getByLabel('Group', { exact: true }).uncheck();
  await expect(canvas).toHaveAttribute('data-group-overlay', '');
});

/** A finished shot trace: 3 s aim, shot at 2 s, follow-through to 3.6 s. */
async function shotTrace(page: Page, mock: Mock, offset = 0) {
  const canvas = page.locator('canvas.target-canvas');
  for (let index = 0; index <= 200; index++) {
    const [x_mm, y_mm] = wiggle(index);
    mock.send({
      type: 'aim',
      seq: offset + index + 1,
      t_us: offset * 10_000 + index * 10_000,
      data: { x_mm, y_mm },
    });
  }
  const shotUs = offset * 10_000 + 2_000_000;
  const [x_mm, y_mm] = wiggle(200);
  mock.send({
    type: 'shot',
    seq: offset + 1,
    t_us: shotUs,
    data: {
      number: offset ? 2 : 1,
      t_us: shotUs,
      x_mm,
      y_mm,
      score_int: 10,
      score_tenths: 102,
      inner_ten: false,
    },
  });
  for (let index = 201; index <= 360; index++) {
    const [px, py] = wiggle(index);
    mock.send({
      type: 'aim',
      seq: offset + index + 1,
      t_us: offset * 10_000 + index * 10_000,
      data: { x_mm: px, y_mm: py },
    });
  }
  await expect(canvas).toHaveAttribute('data-trace-phase', 'waiting_for_exit');
  return shotUs;
}

test('E2E-12 FR-REP-002 replay transport: steps, jump, loop, speed, ghost and colours @viewing', async ({
  page,
}) => {
  const mock = await mockLive(page);
  await openLive(page);
  const canvas = page.locator('canvas.target-canvas');
  const replayUs = async () => Number(await canvas.getAttribute('data-replay-us'));
  const shotUs = await shotTrace(page, mock);
  const tracePoints = await canvas.getAttribute('data-trace-points');
  // At 0.1× the replay of this 2 s trace takes 20 s. At 1× it can end
  // before the next check on a loaded machine (seen in the Windows 11 VM).
  await page.getByLabel('Replay speed').selectOption('0.1');
  await expect(canvas).toHaveAttribute('data-replay-speed', '0.1');
  await page.getByRole('button', { name: 'Replay trace', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-replay-active', 'true');
  // Progressive trace: fewer colours than the complete trace early in the replay.
  await page.getByRole('button', { name: 'Pause replay', exact: true }).click();
  await page.getByRole('button', { name: 'Jump to shot' }).click();
  expect(await replayUs()).toBe(shotUs);
  await page.getByRole('button', { name: 'Step forward one sample' }).click();
  expect(await replayUs()).toBe(shotUs + 10_000);
  await page.getByRole('button', { name: 'Step back one sample' }).click();
  await page.getByRole('button', { name: 'Step back one sample' }).click();
  expect(await replayUs()).toBe(shotUs - 10_000);
  await page.getByRole('button', { name: 'Forward 100 ms' }).click();
  expect(await replayUs()).toBe(shotUs + 90_000);
  await page.getByRole('button', { name: 'Back 100 ms' }).click();
  expect(await replayUs()).toBe(shotUs - 10_000);
  await expect(canvas).not.toHaveAttribute('data-trace-colors', /#ed3939/);
  await page.keyboard.press('.');
  await page.keyboard.press('.');
  await expect(canvas).toHaveAttribute('data-trace-colors', /#ed3939/);
  // Loop window around the shot: −0.5 s … +0.3 s at 1×.
  await page.getByLabel('Replay speed').selectOption('1');
  await page.getByLabel('Loop window').click();
  await page.getByLabel('Loop around the shot').check();
  await page.getByLabel('Loop start before shot (ms)').fill('500');
  await page.getByLabel('Loop end after shot (ms)').fill('300');
  await page.getByLabel('Loop window').click();
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.live.replay_loop'))).toContain('500');
  await page.getByRole('button', { name: 'Replay trace', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-replay-loop', 'true');
  const seen: number[] = [];
  for (let poll = 0; poll < 15; poll++) {
    seen.push(await replayUs());
    await page.waitForTimeout(100);
  }
  const samples = `playhead samples (µs): ${seen.join(', ')}; shot ${shotUs}`;
  expect(Math.min(...seen), samples).toBeGreaterThanOrEqual(shotUs - 500_000);
  expect(Math.max(...seen), samples).toBeLessThanOrEqual(shotUs + 300_000);
  // It wrapped at least once (the playhead went back).
  expect(
    seen.some((value, index) => index > 0 && value < seen[index - 1]),
    samples,
  ).toBe(true);
  await expect(canvas).toHaveAttribute('data-replay-active', 'true');
  // Colour mode change during the replay restyles the progressive trace.
  await page.getByLabel('Trace colours').selectOption('speed');
  await expect(page.getByLabel(/Speed scale 0 to/)).toBeVisible();
  await page.getByLabel('Trace colours').selectOption('oosst');
  await page.getByRole('button', { name: 'Pause replay', exact: true }).click();
  await page.getByRole('button', { name: 'Show complete trace' }).click();
  // Ghost: the previous shot's trace stays faded during the next episode.
  mock.send({ type: 'aim', seq: 400, t_us: 3_700_000, data: { x_mm: 200, y_mm: 0 } });
  mock.send({ type: 'aim', seq: 401, t_us: 4_300_000, data: { x_mm: 200, y_mm: 0 } });
  mock.send({ type: 'aim', seq: 402, t_us: 4_350_000, data: { x_mm: 1, y_mm: 1 } });
  await expect(canvas).toHaveAttribute('data-ghost-points', tracePoints ?? '');
});

test('E2E-16 auto-replay starts after the configured pause and a new episode interrupts it', async ({
  page,
}) => {
  const mock = await mockLive(page);
  await openLive(page);
  const canvas = page.locator('canvas.target-canvas');
  await page.locator('.display-options > summary').click();
  await page.getByLabel('Auto replay pause (ms)').fill('1500');
  await page.getByLabel('Auto-replay rate (%)').fill('50');
  await page.locator('.display-options > summary').click();
  await page.getByLabel('Auto replay', { exact: true }).check();
  await shotTrace(page, mock);
  const finished = Date.now();
  await expect(canvas).toHaveAttribute('data-replay-auto', 'true', { timeout: 5000 });
  expect(Date.now() - finished).toBeGreaterThanOrEqual(1400);
  await expect(canvas).toHaveAttribute('data-replay-speed', '0.5');
  await expect(canvas).toHaveAttribute('data-replay-active', 'true');
  // Leave the canvas for the outside hold and return: a new aiming episode.
  mock.send({ type: 'aim', seq: 500, t_us: 3_700_000, data: { x_mm: 200, y_mm: 0 } });
  mock.send({ type: 'aim', seq: 501, t_us: 4_300_000, data: { x_mm: 200, y_mm: 0 } });
  mock.send({ type: 'aim', seq: 502, t_us: 4_350_000, data: { x_mm: 1, y_mm: 1 } });
  await expect(canvas).toHaveAttribute('data-trace-first-us', '4350000');
  await expect(canvas).toHaveAttribute('data-replay-active', 'false');
  await expect(canvas).toHaveAttribute('data-replay-us', '');
});

test('E2E-17 colour presets recolour the last second at the shot', async ({ page }) => {
  const mock = await mockLive(page);
  await openLive(page);
  await page.getByLabel('Zoom mode').selectOption('fit_black');
  const canvas = page.locator('canvas.target-canvas');
  const colors = { green: '#29a34a', yellow: '#f2c230', blue: '#2687ed', red: '#ed3939', magenta: '#d83bd2' };
  for (let index = 0; index <= 200; index++) {
    const [x_mm, y_mm] = wiggle(index);
    mock.send({ type: 'aim', seq: index + 1, t_us: index * 10_000, data: { x_mm, y_mm } });
  }
  await expect(canvas).toHaveAttribute('data-trace-points', '201');
  // Before the shot the whole trace has the before-shot colour.
  const [green, yellowBefore, blueBefore] = await pixelCount(page, [
    colors.green,
    colors.yellow,
    colors.blue,
  ]);
  expect(green).toBeGreaterThan(0);
  expect(yellowBefore + blueBefore).toBe(0);
  const [x_mm, y_mm] = wiggle(200);
  mock.send({
    type: 'shot',
    seq: 1,
    t_us: 2_000_000,
    data: { number: 1, t_us: 2_000_000, x_mm, y_mm, score_int: 10, score_tenths: 102, inner_ten: false },
  });
  // At the shot the last second turns yellow and blue at once.
  await expect(canvas).toHaveAttribute('data-trace-shot-us', '2000000');
  await expect(canvas).toHaveAttribute('data-trace-colors', '#29a34a,#f2c230,#2687ed');
  const [, yellow, blue] = await pixelCount(page, [colors.green, colors.yellow, colors.blue]);
  expect(yellow).toBeGreaterThan(0);
  expect(blue).toBeGreaterThan(0);
  for (let index = 201; index <= 340; index++) {
    const [px, py] = wiggle(index);
    mock.send({ type: 'aim', seq: index + 1, t_us: index * 10_000, data: { x_mm: px, y_mm: py } });
  }
  await expect(canvas).toHaveAttribute('data-trace-points', '341');
  // OOSST default: red [0, +1 s), magenta after.
  const oosst = await pixelCount(page, [colors.red, colors.magenta]);
  expect(oosst[0]).toBeGreaterThan(0);
  expect(oosst[1]).toBeGreaterThan(0);
  await expect(page.getByLabel('Trace colour legend')).toContainText('-0.25 to 0 s');
  await expect(page.getByLabel('Trace colour legend')).toContainText('After +1 s');
  // "OOSST default" is the only preset (docs/21 Q-UX-2).
  await expect(page.getByLabel('Trace colours').locator('option[value="classic"]')).toHaveCount(0);
});

const storedDisplay = (page: Page) =>
  page.evaluate(
    () => JSON.parse(localStorage.getItem('oosst.v1.view.target.display') ?? '{}') as Record<string, unknown>,
  );

test('FR-LIVE-002 on-target glow shows while the aim point is in the 10.0 zone', async ({ page }) => {
  const mock = await mockLive(page);
  await openLive(page);
  await page.getByLabel('Zoom mode').selectOption('fit_black');
  const canvas = page.locator('canvas.target-canvas');
  const glow = '#8dffae';
  // The AP 10 ring is 11.5 mm across: ±1 mm from the centre is inside the 10.0 zone.
  aims(mock, 0, 60, (index) => [Math.sin(index * 0.1), Math.cos(index * 0.1) * 0.5]);
  await expect(canvas).toHaveAttribute('data-trace-points', '61');
  await expect(canvas).toHaveAttribute('data-on-target', 'true');
  expect((await pixelCount(page, [glow]))[0]).toBeGreaterThan(0);
  // The glow stops when the aim point leaves the 10.0 zone.
  aims(mock, 61, 120, () => [20, 5]);
  await expect(canvas).toHaveAttribute('data-trace-points', '121');
  await expect(canvas).toHaveAttribute('data-on-target', 'false');
  expect((await pixelCount(page, [glow]))[0]).toBe(0);
  // The option is a saved view setting of this browser.
  await page.locator('.display-options > summary').click();
  await page.getByLabel('On-target glow', { exact: true }).uncheck();
  await page.locator('.display-options > summary').click();
  expect((await storedDisplay(page)).on_target_glow).toBe(false);
  aims(mock, 121, 180, () => [0.2, 0.2]);
  await expect(canvas).toHaveAttribute('data-trace-points', '181');
  await expect(canvas).toHaveAttribute('data-on-target', 'false');
  expect((await pixelCount(page, [glow]))[0]).toBe(0);
});

test('FR-LIVE-002 FR-DET-011 trace smoothing redraws the trace from the core', async ({ page }) => {
  const mock = await mockLive(page);
  await openLive(page);
  await page.getByLabel('Zoom mode').selectOption('fit_black');
  const canvas = page.locator('canvas.target-canvas');
  // A hold with a fast tremor.
  aims(mock, 0, 150, (index) => [
    3 * Math.sin(index * 0.05) + 0.6 * Math.sin(index * 1.7),
    0.6 * Math.cos(index * 2.3),
  ]);
  await expect(canvas).toHaveAttribute('data-trace-points', '151');
  await expect(canvas).toHaveAttribute('data-smoothing', 'off');
  const [raw] = await pixelCount(page, ['#29a34a']);
  await page.locator('.display-options > summary').click();
  await page.getByLabel('Smooth the drawn trace', { exact: true }).check();
  await page.locator('.display-options > summary').click();
  await expect(canvas).toHaveAttribute('data-smoothing', 'one_euro');
  expect((await storedDisplay(page)).smoothing).toBe('one_euro');
  // The smoothed path is shorter, so it covers fewer pixels. The samples stay raw.
  const [smoothed] = await pixelCount(page, ['#29a34a']);
  expect(smoothed).toBeGreaterThan(0);
  expect(smoothed).toBeLessThan(raw);
  await expect(canvas).toHaveAttribute('data-trace-points', '151');
});

test('E2E-17 NFR-USA-004 custom colour-interval preset and the CVD palette recolour the trace', async ({
  page,
}) => {
  // The mock sends on the socket of the current page, also after the reload.
  const mock = await mockLive(page);
  await openLive(page);
  await page.getByLabel('Zoom mode').selectOption('fit_black');
  const canvas = page.locator('canvas.target-canvas');
  const cyan = '#00ffff';
  const cvd = ['#e69f00', '#56b4e9', '#009e73', '#f0e442', '#0072b2', '#d55e00', '#cc79a7'];
  // The custom preset starts from the OOSST default intervals.
  await page.getByLabel('Trace colours', { exact: true }).selectOption('custom');
  await page.locator('.display-options > summary').click();
  const editor = page.getByRole('group', { name: 'Custom trace colours' });
  await expect(editor.locator('[data-interval]')).toHaveCount(3);
  await editor.getByRole('button', { name: 'Add interval' }).click();
  await expect(editor.getByLabel('Interval 4 begin (ms)')).toHaveValue('-300');
  await expect(editor.getByLabel('Interval 4 end (ms)')).toHaveValue('0');
  await editor.getByLabel('Interval 4 colour').fill(cyan);
  await page.locator('.display-options > summary').click();
  const stored = await storedDisplay(page);
  expect((stored.trace_colors as { intervals: unknown[] }).intervals[3]).toEqual({
    begin_ms: -300,
    end_ms: 0,
    color: cyan,
  });
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.live.trace_palette'))).toBe('custom');

  const shoot = async () => {
    aims(mock, 0, 200, wiggle);
    await expect(canvas).toHaveAttribute('data-trace-points', '201');
    const [x_mm, y_mm] = wiggle(200);
    mock.send({
      type: 'shot',
      seq: 1,
      t_us: 2_000_000,
      data: { number: 1, t_us: 2_000_000, x_mm, y_mm, score_int: 10, score_tenths: 102, inner_ten: false },
    });
    await expect(canvas).toHaveAttribute('data-trace-shot-us', '2000000');
    aims(mock, 201, 340, wiggle);
    await expect(canvas).toHaveAttribute('data-trace-points', '341');
  };
  await shoot();
  // The interval [−300, 0) ms is cyan. It wins over the blue band [−250, 0) ms.
  await expect(canvas).toHaveAttribute('data-trace-colors', /#00ffff/);
  await expect(canvas).not.toHaveAttribute('data-trace-colors', /#2687ed/);
  const [cyanPixels, yellow, blue] = await pixelCount(page, [cyan, '#f2c230', '#2687ed']);
  expect(cyanPixels).toBeGreaterThan(0);
  expect(yellow).toBeGreaterThan(0);
  expect(blue).toBe(0);
  await expect(page.getByLabel('Trace colour legend')).toContainText('-0.3 to 0 s');

  // The preset is saved per client: a reload keeps it.
  await page.reload();
  await expect(page.getByRole('heading', { name: 'UI fixture', exact: true })).toBeVisible();
  await expect(page.getByLabel('Trace colours', { exact: true })).toHaveValue('custom');
  // The CVD palette takes every interval colour from the safe palette.
  await page.locator('.display-options > summary').click();
  await page.getByLabel('Trace palette').selectOption('cvd_safe');
  await expect(page.getByRole('group', { name: 'Custom trace colours' })).toContainText(
    'nearest safe colour',
  );
  await page.locator('.display-options > summary').click();
  expect((await storedDisplay(page)).palette).toBe('cvd_safe');
  await shoot();
  const colors = ((await canvas.getAttribute('data-trace-colors')) ?? '').split(',');
  expect(colors.length).toBeGreaterThan(2);
  for (const color of colors) expect(cvd).toContain(color);
  const [cyanAfter, safeBlue] = await pixelCount(page, [cyan, '#56b4e9']);
  expect(cyanAfter).toBe(0);
  expect(safeBlue).toBeGreaterThan(0);
});

test('FR-SET-006 shot marker and trace heading display options', async ({ page }) => {
  await mockLive(page);
  await openLive(page);
  const canvas = page.locator('canvas.target-canvas');
  await expect(canvas).toHaveAttribute('data-shot-marker', 'true_calibre');
  await expect(canvas).toHaveAttribute('data-trace-heading-ms', '0');
  await page.locator('.display-options > summary').click();
  await page.locator('[data-setting-key="display.shot_marker"]').selectOption('fixed_px');
  await page.locator('[data-setting-key="display.trace_heading_ms"]').fill('200');
  // A value outside the schema range is not stored.
  await page.locator('[data-setting-key="display.trace_heading_ms"]').fill('900');
  await page.locator('.display-options > summary').click();
  await expect(canvas).toHaveAttribute('data-shot-marker', 'fixed_px');
  await expect(canvas).toHaveAttribute('data-trace-heading-ms', '200');
  const stored = await page.evaluate(() => localStorage.getItem('oosst.v1.view.target.display'));
  expect(JSON.parse(stored ?? '{}')).toMatchObject({ shot_marker: 'fixed_px', trace_heading_ms: 200 });
  await page.reload();
  await expect(canvas).toHaveAttribute('data-shot-marker', 'fixed_px');
  await expect(canvas).toHaveAttribute('data-trace-heading-ms', '200');
});

test('FR-UI-006 light theme select changes the tokens and is stored per client', async ({ page }) => {
  await mockLive(page);
  await openLive(page);
  const root = page.locator('html');
  const theme = page.locator('[data-setting-key="display.theme"]');
  const background = () => page.evaluate(() => getComputedStyle(document.documentElement).backgroundColor);
  const axis = () =>
    page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--chart-axis').trim());
  // No stored value: the schema default (dark).
  await expect(root).toHaveAttribute('data-theme', 'dark');
  const dark = { background: await background(), axis: await axis() };
  await theme.selectOption('light');
  await expect(root).toHaveAttribute('data-theme', 'light');
  expect(await background()).not.toBe(dark.background);
  expect(await axis()).not.toBe(dark.axis);
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.ui.theme'))).toBe('light');
  // The target canvas keeps the target-paper colours.
  await expect(page.locator('canvas.target-canvas')).toBeVisible();
  await page.reload();
  await expect(root).toHaveAttribute('data-theme', 'light');
  // A stored value that is not valid gives the default.
  await page.evaluate(() => localStorage.setItem('oosst.v1.view.ui.theme', 'neon'));
  await page.reload();
  await expect(root).toHaveAttribute('data-theme', 'dark');
});

test('FR-LIVE-009 Space replays the last shot on the live target and pauses it', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  const mock = await mockLive(page);
  await openLive(page);
  const canvas = page.locator('canvas.target-canvas');
  await shotTrace(page, mock);
  await expect(canvas).toHaveAttribute('data-replay-active', 'false');
  await page.locator('body').click({ position: { x: 5, y: 5 } });
  await page.keyboard.press('Space');
  await expect(canvas).toHaveAttribute('data-replay-active', 'true');
  // The replay runs on the live target: the playhead moves.
  const first = Number(await canvas.getAttribute('data-replay-us'));
  await expect.poll(async () => Number(await canvas.getAttribute('data-replay-us'))).toBeGreaterThan(first);
  await page.keyboard.press('Space');
  await expect(canvas).toHaveAttribute('data-replay-active', 'false');
  // The button starts the same replay.
  await page.getByRole('button', { name: 'Replay trace', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-replay-active', 'true');
});

test('NFR-REL-007 an error of History does not stop the other views', async ({ page }) => {
  await mockLive(page);
  const summary = { id: 'broken', title: 'Broken', started_utc: '2026-12-24T08:00:00Z', shots: 1 };
  await page.route('**/api/v1/history/sessions', (route) => route.fulfill({ json: [summary] }));
  await openLive(page);
  // The detail of the mock has no snapshot, so History has an error.
  await page.getByRole('tab', { name: 'History' }).click();
  const error = page.locator('.view-error');
  await expect(error).toContainText('This part of the page has an error.');
  await page.getByRole('tab', { name: 'Live' }).click();
  await expect(page.getByRole('heading', { name: 'UI fixture', exact: true })).toBeVisible();
  await expect(error).toHaveCount(0);
  // The next visit reads the sessions again.
  await page.route('**/api/v1/history/sessions', (route) => route.fulfill({ json: [] }));
  await page.getByRole('tab', { name: 'History' }).click();
  await expect(page.getByRole('heading', { name: 'Session history', exact: true })).toBeVisible();
  await expect(error).toHaveCount(0);
});

test('NFR-REL-007 an error of the Live graphs keeps the target and the session controls', async ({
  page,
}) => {
  await page.addInitScript(() => {
    const observe = ResizeObserver.prototype.observe;
    ResizeObserver.prototype.observe = function (target, options) {
      if (target.matches('.live-graphs .live-plot')) throw new Error('graph fixture error');
      observe.call(this, target, options);
    };
  });
  const mock = await mockLive(page);
  await openLive(page);
  aims(mock, 0, 100, wiggle);
  await expect(page.locator('.view-error')).toContainText('graph fixture error');
  await expect(page.locator('canvas.target-canvas')).toBeVisible();
  await expect(page.locator('.session-bar').getByRole('heading', { name: 'UI fixture' })).toBeVisible();
  await expect(page.getByRole('tab', { name: 'Shots' })).toBeVisible();
});

test('FR-UI-004 a page from before an update loads the new version with one button', async ({ page }) => {
  let updated = true;
  await page.route('**/api/v1/diagnostics', async (route) => {
    const real = (await (await route.fetch()).json()) as { station: { core_version: string } };
    if (updated) real.station.core_version = '9.9.9';
    await route.fulfill({ json: real });
  });
  await page.goto('/');
  const version = page.locator('[data-banner="version"]');
  await expect(version).toContainText('station runs 9.9.9');
  updated = false;
  const loaded = page.waitForEvent('load');
  await version.getByRole('button', { name: 'Load the page again' }).click();
  await loaded;
  await expect(page.locator('.status-footer')).toBeVisible();
  await expect(version).toHaveCount(0);
});
