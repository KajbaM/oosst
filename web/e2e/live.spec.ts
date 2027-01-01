/// <reference types="node" />
import { Buffer } from 'node:buffer';
import { spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { APIRequestContext, Page } from '@playwright/test';
import { expect, test } from '@playwright/test';
import { decodeAimFrame, jsonFrame } from './aimFrames';
import { PreviewStream } from './previewStream';
import { openAdvanced, openSettings, selectSettingsGroup } from './settingsNav';
import { practiceAppSettings } from './appSettings';

// The tests of this file do not need each other. Two workers, each with its
// own station, run them at the same time.
test.describe.configure({ mode: 'parallel' });

// A failed test, also one of another file, can leave its session active. The
// station then refuses a new session, so one failure would fail later tests.
test.beforeEach(({ request }) => endRunningSession(request));

test('FR-LIVE-001 FR-LIVE-006 creates a session and receives a scored simulated shot @viewing', async ({
  page,
  request,
}) => {
  const trace = new Map<number, string>();
  let shotMatchesTrace = false;
  page.on('websocket', (socket) =>
    socket.on('framereceived', ({ payload }) => {
      // Aim samples come in binary batches with f32 coordinates (docs/17 §3.5.1).
      for (const sample of decodeAimFrame(payload) ?? []) {
        trace.set(sample.t_us, JSON.stringify([sample.x_mm, sample.y_mm]));
      }
      const event = jsonFrame(payload) as {
        type: string;
        t_us: number;
        data: { x_mm: number; y_mm: number };
      } | null;
      if (event?.type === 'shot.created') {
        const position = JSON.stringify([Math.fround(event.data.x_mm), Math.fround(event.data.y_mm)]);
        shotMatchesTrace = trace.get(event.t_us) === position;
      }
    }),
  );
  await page.goto('/');
  await expect(page.getByText('STATION CONNECTED')).toBeVisible();
  // The UI runs the same core version as the station (A2). The version
  // comes from the station, so a release version bump needs no test change.
  const about = (await (await request.get('/api/v1/about')).json()) as { core_version: string };
  await expect(page.locator('html')).toHaveAttribute('data-core-version', about.core_version);
  await expect(
    page.locator('canvas[aria-label="Target with live aiming trace and shot markers"]'),
  ).toBeVisible();
  await page.getByRole('button', { name: 'New session' }).click();
  await expect(page.getByRole('combobox', { name: 'Session preset' })).toHaveValue('free_training');
  await page.getByRole('button', { name: 'Simulator' }).click();
  await page.getByRole('button', { name: 'Create session' }).click();
  // Free training starts when it is created (preset `start: auto`).
  await expect(page.getByText('RUNNING')).toBeVisible();
  // The first shot enables these buttons and moves no session control.
  const waiting = ['Undo shot', 'Adjust last shot'].map((name) =>
    page.getByRole('button', { name, exact: true }),
  );
  for (const button of waiting) await expect(button).toBeDisabled();
  const end = page.getByRole('button', { name: 'End session' });
  const before = await end.boundingBox();
  await page.getByRole('button', { name: 'Simulate shot' }).click();
  await expect(page.getByText('Shots 1')).toBeVisible();
  for (const button of waiting) await expect(button).toBeEnabled();
  expect((await end.boundingBox())?.x).toBe(before?.x);
  await expect.poll(() => shotMatchesTrace).toBe(true);
  await expect(page.locator('.shots-section .table-scroll tbody tr')).toHaveCount(1);
  await expect(page.getByText('STREAMING')).toBeVisible();
  await page.getByRole('button', { name: 'Pause session' }).click();
  await expect(page.getByText('PAUSED')).toBeVisible();
  await page.getByRole('button', { name: 'Resume' }).click();
  await expect(page.getByText('RUNNING')).toBeVisible();
  await page.getByRole('button', { name: 'End session' }).click();
  await expect(page.getByText('ENDED', { exact: true })).toBeVisible();
});

test('FR-DATA-001 previous shots and session analysis survive browser reload', async ({
  page,
  request,
}, testInfo) => {
  test.setTimeout(60_000);
  const configured = await request.put('/api/v1/settings/trace', { data: { outside_hold_ms: 1000 } });
  expect(configured.ok()).toBe(true);
  const created = await request.post('/api/v1/session', {
    data: { title: 'Archived training test', target_id: 'issf_10m_air_pistol', input_mode: 'simulator' },
  });
  expect(created.ok()).toBe(true);
  const session = (await created.json()) as { session_id: string };
  // Free training starts when it is created (preset `start: auto`).
  expect(((await (await request.get('/api/v1/session')).json()) as { status: string }).status).toBe(
    'running',
  );
  await expect
    .poll(
      async () =>
        ((await (await request.get('/api/v1/session')).json()) as { elapsed_us: number }).elapsed_us,
      { timeout: 4000 },
    )
    .toBeGreaterThan(1_000_000);
  expect((await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } })).ok()).toBe(true);
  // The manual shot uses the first simulator cycle's trace; the second shot is
  // the automatic one planned in the hold of the next 11 s cycle (~14-16 s).
  await expect
    .poll(
      async () =>
        ((await (await request.get('/api/v1/session')).json()) as { shots: unknown[] }).shots.length,
      { timeout: 25_000 },
    )
    .toBeGreaterThanOrEqual(2);
  const running = (await (await request.get('/api/v1/session')).json()) as {
    shots: { number: number; t_us: number; score_tenths: number }[];
  };
  const second = running.shots[1];
  await expect
    .poll(
      async () =>
        ((await (await request.get('/api/v1/session')).json()) as { elapsed_us: number }).elapsed_us,
      { timeout: 5000 },
    )
    .toBeGreaterThan(second.t_us + 1_500_000);
  const detail = (await (await request.get(`/api/v1/history/sessions/${session.session_id}`)).json()) as {
    snapshot: { shots: typeof running.shots };
    analysis: { total_tenths: number; shots: number };
  };
  expect(detail.analysis.shots).toBe(detail.snapshot.shots.length);
  expect(detail.analysis.total_tenths).toBe(
    detail.snapshot.shots.reduce((sum, shot) => sum + shot.score_tenths, 0),
  );
  const firstReplay = (await (
    await request.get(`/api/v1/history/sessions/${session.session_id}/shots/1`)
  ).json()) as { points: { t_us: number }[]; complete: boolean };
  expect(firstReplay.points.length).toBeGreaterThan(30);
  expect(firstReplay.complete).toBe(true);
  expect(firstReplay.points.some((point) => point.t_us > detail.snapshot.shots[0].t_us)).toBe(true);

  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.goto('/');
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  await expect(page.getByRole('tab', { name: 'History' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('heading', { name: 'Shot 1 replay', exact: true })).toBeVisible();
  const canvas = page.locator('canvas.target-canvas');
  await expect.poll(async () => Number(await canvas.getAttribute('data-trace-points'))).toBeGreaterThan(30);
  await page.getByLabel('Auto replay', { exact: true }).uncheck();
  await expect(page.getByRole('button', { name: 'Replay trace', exact: true })).toBeEnabled();
  await page.getByRole('button', { name: 'Replay trace', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-replay-active', 'true');
  const firstSampleUs = Number(await canvas.getAttribute('data-trace-first-us'));
  await expect
    .poll(async () => Number(await canvas.getAttribute('data-replay-us')) - firstSampleUs, { timeout: 4000 })
    .toBeGreaterThan(1_200_000);
  await page.getByRole('button', { name: 'Pause replay', exact: true }).click();
  await page.getByLabel('Replay position').press('Home');
  await page.getByLabel('Replay position').press('ArrowRight');
  await expect(canvas).not.toHaveAttribute('data-replay-us', '');
  await expect(canvas).toHaveAttribute('data-visible-shots', '0');
  await expect.poll(async () => Number(await canvas.getAttribute('data-ghost-points'))).toBeGreaterThan(30);
  await page.getByRole('button', { name: 'Show complete trace' }).click();
  await page.locator('.analysis-options > summary').click();
  await page.getByLabel('Raw diagnostic metrics', { exact: true }).check();
  for (const graph of ['Speed', 'X / Y position', 'Aim score', 'Shot timing shift', 'Shot intervals']) {
    await page.getByLabel(`Show ${graph} graph`, { exact: true }).check();
  }
  await page.getByLabel('Show 10.5 hold', { exact: true }).check();
  await page.getByLabel('Show Aiming time', { exact: true }).uncheck();
  await page.getByLabel('Control window', { exact: true }).selectOption('2000');
  await page.locator('.analysis-options > summary').click();
  await expect(page.locator('[aria-label="Shot trace analysis"]')).toContainText('Raw speed');
  await expect(page.locator('[aria-label="Selected shot metrics"]')).toContainText('10.5 hold');
  await expect(page.locator('[aria-label="Selected shot metrics"]')).not.toContainText('Aiming time');
  for (const graph of ['Score vs time', 'Aim score', 'Shot timing shift', 'Shot intervals']) {
    await expect(page.getByRole('region', { name: `${graph} graph`, exact: true })).toBeVisible();
  }
  // The per-shot graphs are synchronised timeline lanes (FR-REP-003).
  for (const lane of ['Distance from centre', 'Speed', 'X / Y position', 'Audio envelope']) {
    await expect(page.getByRole('region', { name: `${lane} lane`, exact: true })).toBeVisible();
  }
  const speedGraph = page.getByRole('img', { name: 'Speed plotted data' });
  await speedGraph.scrollIntoViewIfNeeded();
  const graphBounds = await speedGraph.boundingBox();
  if (!graphBounds) throw new Error('Speed plot bounds missing');
  // A click on a lane moves the replay.
  await page.mouse.click(graphBounds.x + graphBounds.width * 0.6, graphBounds.y + 60);
  await expect(canvas).not.toHaveAttribute('data-replay-us', '');
  await page.getByRole('button', { name: 'Show complete trace' }).click();
  await page.getByRole('button', { name: 'Replay shot 2', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Shot 2 replay', exact: true })).toBeVisible();
  await expect(canvas).toHaveAttribute('data-trace-shot-us', String(second.t_us));
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-trace-shot-us', String(detail.snapshot.shots[0].t_us));
  // The session values show only in the info panel (FR-PAR-007).
  await expect(page.locator('.history-analysis .stats-info')).toContainText('Extreme spread');
  await page.screenshot({ path: testInfo.outputPath('history-desktop.png'), fullPage: true });
  await page.setViewportSize({ width: 390, height: 844 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await page.screenshot({ path: testInfo.outputPath('history-mobile.png'), fullPage: true });
  await page.getByRole('button', { name: 'Shot group', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Session shot group' })).toBeVisible();
  await expect(canvas).toHaveAttribute('data-trace-points', '0');
  await page.reload();
  await page.getByRole('tab', { name: 'History' }).click();
  await page.locator('.analysis-options > summary').click();
  await expect(page.getByLabel('Control window', { exact: true })).toHaveValue('2000');
  await expect(page.getByLabel('Show Speed graph', { exact: true })).toBeChecked();
  await expect(page.getByLabel('Show Aiming time', { exact: true })).not.toBeChecked();
  await page.locator('.analysis-options > summary').click();
  await expect(page.getByRole('heading', { name: 'Archived training test', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-trace-shot-us', String(detail.snapshot.shots[0].t_us));
  const missing = await request.get(`/api/v1/history/sessions/${session.session_id}/shots/999`);
  expect(missing.status()).toBe(404);
  expect(
    (await request.get(`/api/v1/history/sessions/${session.session_id}/metrics?control_ms=0`)).status(),
  ).toBe(400);
  expect(
    (await request.get(`/api/v1/history/sessions/${session.session_id}/shots/1?control_ms=5001`)).status(),
  ).toBe(400);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
});

test('FR-LIVE-002 visual settings change canvas and persist without changing shot data', async ({
  page,
}, testInfo) => {
  const shots = Array.from({ length: 12 }, (_, index) => ({
    number: index + 1,
    t_us: index * 1_000_000,
    x_mm: index - 6,
    y_mm: index % 3,
    score_int: 9,
    score_tenths: 95 + (index % 10),
    inner_ten: false,
  }));
  const snapshot = {
    session_id: 'visual-fixture',
    status: 'running',
    title: 'Visual preferences',
    target_id: 'issf_10m_air_pistol',
    input_mode: 'simulator',
    elapsed_us: 12_000_000,
    shots,
  };
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: snapshot }));
  let send: (event: object) => void = () => {};
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    send = (event) => socket.send(JSON.stringify(event));
    send({ type: 'state', data: snapshot });
  });
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Visual preferences', exact: true })).toBeVisible();
  send({ type: 'aim', seq: 1, t_us: 12_000_000, data: { x_mm: -50, y_mm: 0 } });
  send({ type: 'aim', seq: 2, t_us: 12_010_000, data: { x_mm: -50, y_mm: 0 } });
  send({ type: 'aim', seq: 3, t_us: 12_020_000, data: { x_mm: -40, y_mm: 0 } });
  const canvas = page.locator('canvas.target-canvas');
  await expect(canvas).toHaveAttribute('data-trace-points', '3');
  await page.locator('.display-options > summary').click();
  await page.getByLabel('Trace line width', { exact: true }).fill('5.5');
  await page.getByLabel('Show scores on target', { exact: true }).check();
  const withRings = await canvas.evaluate((element: HTMLCanvasElement) => element.toDataURL());
  await page.getByLabel('Show scoring rings', { exact: true }).uncheck();
  await expect(canvas).toHaveAttribute('data-show-rings', 'false');
  expect(await canvas.evaluate((element: HTMLCanvasElement) => element.toDataURL())).not.toBe(withRings);
  // The inner ten ring and the ring numbers are separate options, on by default (FR-LIVE-001).
  for (const [label, attribute] of [
    ['Show inner ten ring', 'data-show-inner-ten'],
    ['Show ring numbers', 'data-show-ring-numbers'],
  ]) {
    await expect(canvas).toHaveAttribute(attribute, 'true');
    const before = await canvas.evaluate((element: HTMLCanvasElement) => element.toDataURL());
    await page.getByLabel(label, { exact: true }).uncheck();
    await expect(canvas).toHaveAttribute(attribute, 'false');
    expect(await canvas.evaluate((element: HTMLCanvasElement) => element.toDataURL())).not.toBe(before);
  }
  await page.getByRole('button', { name: 'Warm card paper', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-paper-color', '#f4e7b5');
  const pixel = await canvas.evaluate((element: HTMLCanvasElement) =>
    Array.from(element.getContext('2d')!.getImageData(0, 0, 1, 1).data),
  );
  expect(pixel.slice(0, 3)).toEqual([244, 231, 181]);
  await page.getByLabel('Trace colours', { exact: true }).selectOption('speed');
  // Auto scale: the fastest movement of this trace is the top (red) stop.
  await expect(canvas).toHaveAttribute('data-trace-colors', /#e5383b/);
  await expect(page.locator('[aria-label="Trace colour legend"]')).toContainText('Speed (mm/s)');
  await expect(page.locator('.gradient-tick').first()).toHaveText('0');
  await page.getByLabel('Fade between colours', { exact: true }).check();
  await expect(canvas).toHaveAttribute('data-fade-colors', 'true');
  await page.getByLabel('Show shots', { exact: true }).selectOption('last');
  await expect(canvas).toHaveAttribute('data-visible-shots', '1');
  await page.getByLabel('Show shots', { exact: true }).selectOption('series');
  await expect(canvas).toHaveAttribute('data-visible-shots', '2');
  await page.getByLabel('Series', { exact: true }).selectOption('1');
  await expect(canvas).toHaveAttribute('data-visible-shots', '10');
  await page.getByLabel('Show shots', { exact: true }).selectOption('session');
  await expect(canvas).toHaveAttribute('data-visible-shots', '12');
  await page.getByLabel('Show shots', { exact: true }).selectOption('selected');
  await page.getByLabel('Selected shot', { exact: true }).selectOption('3');
  await expect(canvas).toHaveAttribute('data-shot-numbers', '3');
  await page.getByLabel('Show shots', { exact: true }).selectOption('session');
  await page.getByLabel('Show shots', { exact: true }).selectOption('none');
  await expect(canvas).toHaveAttribute('data-visible-shots', '0');
  await page.getByLabel('Show shots', { exact: true }).selectOption('session');
  await page.getByLabel('Trace colours', { exact: true }).selectOption('score');
  await expect(page.locator('[aria-label="Trace colour legend"]')).toContainText('10');
  await page.getByLabel('Trace colours', { exact: true }).selectOption('speed');
  await page.setViewportSize({ width: 390, height: 844 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await page.screenshot({ path: testInfo.outputPath('display-options-mobile.png'), fullPage: true });
  await page.reload();
  await page.locator('.display-options > summary').click();
  await expect(page.getByLabel('Trace line width', { exact: true })).toHaveValue('5.5');
  await expect(page.getByLabel('Show scoring rings', { exact: true })).not.toBeChecked();
  await expect(page.getByLabel('Show scores on target', { exact: true })).toBeChecked();
  await expect(page.getByLabel('Fade between colours', { exact: true })).toBeChecked();
  await expect(page.getByLabel('Trace colours', { exact: true })).toHaveValue('speed');
  await expect(page.locator('.shots-section .table-scroll tbody tr')).toHaveCount(12);
});

test('FR-LIVE-002 trace lifecycle and shot colors @viewing', async ({ page }, testInfo) => {
  const snapshot = {
    session_id: 'trace-a',
    status: 'running',
    title: 'Trace lifecycle',
    target_id: 'issf_10m_air_pistol',
    input_mode: 'simulator',
    elapsed_us: 0,
    shots: [] as object[],
  };
  await page.route('**/api/v1/settings/trace', (route) => route.fulfill({ json: { outside_hold_ms: 1500 } }));
  let releaseBootstrap = () => {};
  const bootstrap = new Promise<void>((resolve) => {
    releaseBootstrap = resolve;
  });
  await page.route('**/api/v1/session', async (route) => {
    await bootstrap;
    await route.fulfill({
      json: { ...snapshot, session_id: 'stale-bootstrap', title: 'Stale bootstrap', status: 'created' },
    });
  });
  let send: (event: object) => void = () => {
    throw new Error('WebSocket not connected');
  };
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    send = (event) => socket.send(JSON.stringify(event));
    send({ type: 'state', data: snapshot });
    send({ type: 'trace_settings', data: { outside_hold_ms: 1500 } });
  });
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.goto('/');
  await expect(page.getByText('STATION CONNECTED')).toBeVisible();
  await expect(page.getByText('Trace lifecycle', { exact: true })).toBeVisible();
  await page.getByLabel('Auto replay', { exact: true }).uncheck();
  // Zoom 1 frames the scoring area (the default zoom mode is fit black).
  await page.getByLabel('Zoom mode').selectOption('fit_scoring');
  const canvas = page.locator('canvas.target-canvas');
  const aim = (index: number) => ({
    type: 'aim',
    seq: index + 1,
    t_us: index * 50_000,
    data: { x_mm: -50 + index * 1.4, y_mm: Math.sin(index * 0.18) * 20 },
  });
  send(aim(0));
  await expect(canvas).toHaveAttribute('data-trace-points', '1');
  const bootstrapResponse = page.waitForResponse((response) => response.url().endsWith('/api/v1/session'));
  releaseBootstrap();
  await (await bootstrapResponse).finished();
  await page.evaluate(
    () => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve()))),
  );
  await expect(page.getByText('Trace lifecycle', { exact: true })).toBeVisible();
  await expect(canvas).toHaveAttribute('data-trace-points', '1');
  for (let index = 0; index <= 40; index++) send(aim(index));
  await expect(canvas).toHaveAttribute('data-trace-points', '41');
  await expect(canvas).toHaveAttribute('data-trace-colors', '#29a34a');
  const shot = {
    number: 1,
    t_us: 2_000_000,
    x_mm: 6,
    y_mm: Math.sin(40 * 0.18) * 20,
    score_int: 8,
    score_tenths: 80,
    inner_ten: false,
  };
  send({ type: 'shot', seq: 1, t_us: shot.t_us, data: shot });
  for (let index = 41; index <= 70; index++) send(aim(index));
  await expect(canvas).toHaveAttribute('data-trace-points', '71');
  await expect(canvas).toHaveAttribute('data-trace-shot-us', '2000000');
  const colors = ['#29a34a', '#f2c230', '#2687ed', '#ed3939', '#d83bd2'];
  for (const color of colors) await expect(canvas).toHaveAttribute('data-trace-colors', new RegExp(color));
  const pixelCounts = await canvas.evaluate((element: HTMLCanvasElement, colors) => {
    const context = element.getContext('2d');
    if (!context) throw new Error('Missing canvas');
    const pixels = context.getImageData(0, 0, element.width, element.height).data;
    return colors.map((color) => {
      const rgb = [1, 3, 5].map((offset) => Number.parseInt(color.slice(offset, offset + 2), 16));
      let count = 0;
      for (let index = 0; index < pixels.length; index += 4) {
        if (pixels[index] === rgb[0] && pixels[index + 1] === rgb[1] && pixels[index + 2] === rgb[2]) count++;
      }
      return count;
    });
  }, colors);
  expect(pixelCounts.every((count) => count > 0)).toBe(true);
  await page.screenshot({ path: testInfo.outputPath('trace-desktop.png'), fullPage: true });
  await page.setViewportSize({ width: 390, height: 844 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await page.screenshot({ path: testInfo.outputPath('trace-mobile.png'), fullPage: true });
  // The `classic` preset is removed (docs/21 Q-UX-2). The custom preset
  // starts from the OOSST default intervals and is saved per client.
  const traceColors = page.getByLabel('Trace colours');
  await expect(traceColors.locator('option[value="classic"]')).toHaveCount(0);
  await traceColors.selectOption('custom');
  await expect(canvas).toHaveAttribute('data-trace-colors', /#d83bd2/);
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.live.trace_palette'))).toBe('custom');
  send(aim(71));
  await expect(canvas).toHaveAttribute('data-trace-points', '71');
  await expect(canvas).toHaveAttribute('data-trace-first-us', '0');
  await expect(canvas).toHaveAttribute('data-trace-shot-us', '2000000');
  await expect(canvas).toHaveAttribute('data-trace-phase', 'waiting_for_exit');
  // At 0.1× the replay of this 3.55 s trace takes 35.5 s. At 1× it can end
  // before the next check on a loaded machine (seen in the Windows 10 VM).
  await page.getByLabel('Replay speed').selectOption('0.1');
  await page.getByRole('button', { name: 'Replay trace', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-replay-active', 'true');
  await page.getByRole('button', { name: 'Pause replay', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-replay-active', 'false');
  await page.getByLabel('Replay position').press('Home');
  await page.getByLabel('Replay position').press('ArrowRight');
  await expect(canvas).toHaveAttribute('data-replay-us', '1000');
  await expect(canvas).toHaveAttribute('data-trace-points', '71');
  await page.getByRole('button', { name: 'Show complete trace' }).click();
  await expect(canvas).toHaveAttribute('data-replay-us', '');
  await page.getByLabel('Replay speed').selectOption('2');
  await page.getByRole('button', { name: 'Zoom in', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-zoom', '1.25');
  await canvas.hover();
  await page.mouse.wheel(0, -100);
  await expect.poll(async () => Number(await canvas.getAttribute('data-zoom'))).toBeGreaterThan(1.25);
  const bounds = await canvas.boundingBox();
  if (!bounds) throw new Error('Canvas bounds missing');
  await page.mouse.move(bounds.x + bounds.width / 2, bounds.y + bounds.height / 2);
  await page.mouse.down();
  await page.mouse.move(bounds.x + bounds.width / 2 + 20, bounds.y + bounds.height / 2 + 10);
  await page.mouse.up();
  await expect.poll(async () => Number(await canvas.getAttribute('data-pan-x'))).not.toBe(0);
  await page.getByRole('button', { name: 'Fit target' }).click();
  await expect(canvas).toHaveAttribute('data-zoom', '1');
  await expect(canvas).toHaveAttribute('data-pan-x', '0');
  send({ type: 'aim', seq: 73, t_us: 3_600_000, data: { x_mm: 100, y_mm: 0 } });
  await expect(canvas).toHaveAttribute('data-trace-phase', 'waiting_for_exit');
  // FR-LIVE-011: the text tells what the next shot needs.
  const traceState = page.getByRole('status', { name: 'Trace state' });
  await expect(traceState).toHaveText('NEXT SHOT: FIRST MOVE THE AIM OFF THE TARGET');
  send({ type: 'aim', seq: 74, t_us: 3_700_000, data: { x_mm: 200, y_mm: 0 } });
  await expect(canvas).toHaveAttribute('data-trace-phase', 'outside_dwell');
  send({ type: 'aim', seq: 75, t_us: 4_000_000, data: { x_mm: 0, y_mm: 0 } });
  await expect(canvas).toHaveAttribute('data-trace-phase', 'waiting_for_exit');
  send({ type: 'aim', seq: 76, t_us: 4_100_000, data: { x_mm: 200, y_mm: 0 } });
  send({ type: 'aim', seq: 77, t_us: 5_599_999, data: { x_mm: 200, y_mm: 0 } });
  await expect(canvas).toHaveAttribute('data-trace-phase', 'outside_dwell');
  await expect(canvas).toHaveAttribute('data-outside-elapsed-us', '1499999');
  await expect(traceState).toHaveText('OFF THE TARGET 1.5 / 1.5 s');
  send({ type: 'aim', seq: 78, t_us: 5_600_000, data: { x_mm: 200, y_mm: 0 } });
  await expect(canvas).toHaveAttribute('data-trace-phase', 'waiting_for_return');
  await expect(traceState).toHaveText('READY FOR THE NEXT SHOT');
  await page.getByRole('button', { name: 'Replay trace', exact: true }).click();
  send({ type: 'aim', seq: 79, t_us: 5_650_000, data: { x_mm: 40, y_mm: -20 } });
  send({ type: 'aim', seq: 80, t_us: 5_700_000, data: { x_mm: 42, y_mm: -18 } });
  await expect(canvas).toHaveAttribute('data-trace-first-us', '5650000');
  await expect(canvas).toHaveAttribute('data-replay-active', 'false');
  await expect(canvas).toHaveAttribute('data-ghost-points', '71');
  const withGhost = await canvas.evaluate((element: HTMLCanvasElement) => element.toDataURL());
  await page.getByLabel('Ghost trace', { exact: true }).uncheck();
  await expect(canvas).toHaveAttribute('data-ghost-points', '0');
  const withoutGhost = await canvas.evaluate((element: HTMLCanvasElement) => element.toDataURL());
  expect(withGhost).not.toBe(withoutGhost);
  await page.getByLabel('Ghost trace', { exact: true }).check();
  await expect(canvas).toHaveAttribute('data-ghost-points', '71');
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.screenshot({ path: testInfo.outputPath('ghost-zoom-desktop.png'), fullPage: true });
  await page.setViewportSize({ width: 390, height: 844 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await page.screenshot({ path: testInfo.outputPath('ghost-zoom-mobile.png'), fullPage: true });
  const secondShot = { ...shot, number: 2, t_us: 5_700_000 };
  send({ type: 'shot', seq: 2, t_us: secondShot.t_us, data: secondShot });
  send({ type: 'aim', seq: 81, t_us: 7_250_000, data: { x_mm: 0, y_mm: 0 } });
  await expect(canvas).toHaveAttribute('data-ghost-points', '0');
  await expect(canvas).toHaveAttribute('data-trace-phase', 'waiting_for_exit');
  await page.getByLabel('Auto replay', { exact: true }).check();
  await expect.poll(async () => await canvas.getAttribute('data-replay-us')).not.toBe('');
  await page.getByLabel('Auto replay', { exact: true }).uncheck();
  await page.getByRole('button', { name: 'Show complete trace' }).click();
  send({
    type: 'state',
    data: { ...snapshot, status: 'paused', elapsed_us: 7_300_000, shots: [shot, secondShot] },
  });
  await expect(page.getByText('PAUSED', { exact: true })).toBeVisible();
  send({ type: 'state', data: { ...snapshot, elapsed_us: 7_300_000, shots: [shot, secondShot] } });
  send({ type: 'aim', seq: 82, t_us: 7_400_000, data: { x_mm: 0, y_mm: 0 } });
  await expect(canvas).toHaveAttribute('data-trace-first-us', '5650000');
  send({ type: 'tracking_lost', t_us: 7_450_000, data: {} });
  send({ type: 'aim', seq: 83, t_us: 7_500_000, data: { x_mm: 0, y_mm: 0 } });
  await expect(canvas).toHaveAttribute('data-trace-first-us', '5650000');
  send({ type: 'tracking_lost', t_us: 7_600_000, data: {} });
  send({ type: 'state', data: { ...snapshot, elapsed_us: 9_100_000, shots: [shot, secondShot] } });
  send({ type: 'aim', seq: 84, t_us: 9_150_000, data: { x_mm: 0, y_mm: 0 } });
  await expect(canvas).toHaveAttribute('data-trace-first-us', '9150000');
  send({
    type: 'state',
    data: { ...snapshot, session_id: 'other-page', target_id: 'issf_10m_air_rifle', input_mode: 'camera' },
  });
  await expect(canvas).toHaveAttribute('data-trace-points', '0');
  send({ type: 'aim', seq: 1, t_us: 10_000, data: { x_mm: 1, y_mm: 2 } });
  await expect(canvas).toHaveAttribute('data-trace-points', '1');
  await expect(canvas).toHaveAttribute('data-trace-first-us', '10000');
  await expect(page.getByRole('button', { name: 'Simulate shot', exact: true })).toHaveCount(0);
  send({ type: 'shot', seq: 1, t_us: 10_000, data: { ...shot, t_us: 10_000, x_mm: 1, y_mm: 2 } });
  send({ type: 'aim', seq: 2, t_us: 30_000, data: { x_mm: 2, y_mm: 3 } });
  await expect(canvas).toHaveAttribute('data-trace-colors', '#ed3939');
  await page.getByRole('button', { name: 'Zoom in', exact: true }).click();
  await page.reload();
  await expect(page.getByLabel('Trace colours')).toHaveValue('custom');
  await expect(page.getByLabel('Ghost trace', { exact: true })).toBeChecked();
  await expect(page.getByLabel('Auto replay', { exact: true })).not.toBeChecked();
  await expect(page.getByLabel('Replay speed')).toHaveValue('2');
  await expect(canvas).toHaveAttribute('data-zoom', '1.25');
});

test('FR-LIVE-002 outside canvas duration settings reach every page', async ({ page, context }) => {
  let settings = { outside_hold_ms: 1500 };
  const sockets: { send(data: string): void }[] = [];
  await context.route('**/api/v1/settings/trace', async (route) => {
    if (route.request().method() === 'PUT') {
      settings = route.request().postDataJSON() as typeof settings;
      for (const socket of sockets) socket.send(JSON.stringify({ type: 'trace_settings', data: settings }));
    }
    await route.fulfill({ json: settings });
  });
  await context.route('**/api/v1/devices/cameras', (route) => route.fulfill({ json: [] }));
  await context.route('**/api/v1/devices/audio', (route) => route.fulfill({ json: [] }));
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    sockets.push(socket);
    socket.send(JSON.stringify({ type: 'trace_settings', data: settings }));
  });
  const observer = await context.newPage();
  await observer.routeWebSocket('**/api/v1/ws', (socket) => {
    sockets.push(socket);
    socket.send(JSON.stringify({ type: 'trace_settings', data: settings }));
  });
  await observer.goto('/');
  await expect(observer.locator('canvas.target-canvas')).toHaveAttribute(
    'data-outside-required-us',
    '1500000',
  );
  await page.goto('/');
  await openSettings(page, 'Scoring and display');
  await expect(page.getByLabel('Time off the target before the next shot (s)')).toHaveValue('1.5');
  await page.getByLabel('Time off the target before the next shot (s)').fill('2');
  // FR-SET-001: a valid value applies when the field loses the focus.
  await page.getByLabel('Time off the target before the next shot (s)').blur();
  await expect(page.getByRole('status', { name: 'Saved trace settings' })).toContainText('2 s');
  expect(settings.outside_hold_ms).toBe(2000);
  await expect(observer.locator('canvas.target-canvas')).toHaveAttribute(
    'data-outside-required-us',
    '2000000',
  );
  await page.reload();
  await openSettings(page, 'Scoring and display');
  await expect(page.getByLabel('Time off the target before the next shot (s)')).toHaveValue('2');
  await observer.close();
});

test('FR-LIVE-002 rejects invalid outside durations without changing saved settings', async ({ request }) => {
  const before = (await (await request.get('/api/v1/settings/trace')).json()) as { outside_hold_ms: number };
  for (const outside_hold_ms of [0, 99, 10_001]) {
    const response = await request.put('/api/v1/settings/trace', { data: { outside_hold_ms } });
    expect(response.status()).toBe(400);
  }
  const after = (await (await request.get('/api/v1/settings/trace')).json()) as { outside_hold_ms: number };
  expect(after).toEqual(before);
});

test('FR-CAP-003 FR-PAR-011 keeps one decoded preview image until stopped and shows the flicker warning', async ({
  page,
}) => {
  const deviceId = 'preview-fixture';
  const mode = { fourcc: 'MJPG', width: 640, height: 480, interval_numerator: 1, interval_denominator: 25 };
  const stream = await PreviewStream.start();
  await stream.draw(page);
  await page.route('**/api/v1/settings', (route) =>
    route.fulfill({
      json: {
        schema_version: 1,
        selected_device_id: deviceId,
        controls: {},
        modes: { [deviceId]: mode },
        calibrations: {},
      },
    }),
  );
  await page.route('**/api/v1/devices/cameras', (route) =>
    route.fulfill({
      json: [
        {
          id: deviceId,
          name: 'Preview fixture',
          path: '/dev/preview-fixture',
          available: true,
        },
      ],
    }),
  );
  await page.route(`**/api/v1/devices/cameras/${deviceId}/controls`, (route) => route.fulfill({ json: [] }));
  await page.route(`**/api/v1/devices/cameras/${deviceId}/modes`, (route) =>
    route.fulfill({
      json: {
        id: deviceId,
        formats: [
          {
            fourcc: 'MJPG',
            description: 'Motion JPEG',
            sizes: [
              {
                width: 640,
                height: 480,
                frame_rates: [{ interval_numerator: 1, interval_denominator: 25, fps: 25 }],
              },
            ],
          },
        ],
      },
    }),
  );
  let previewRequests = 0;
  await page.route(`**/api/v1/devices/cameras/${deviceId}/detection`, (route) => {
    return route.fulfill({
      json: {
        found: true,
        center_x_px: 320,
        center_y_px: 240,
        radius_px: 80,
        confidence: 0.9,
        quality: 'ok',
      },
    });
  });
  await page.route(`**/api/v1/devices/cameras/${deviceId}/calibration/scale`, (route) =>
    route.fulfill({
      json: {
        target_id: 'issf_10m_air_pistol',
        px_per_nominal_mm: 2,
        image_width: 640,
        image_height: 480,
        zero_x_mm: 0,
        zero_y_mm: 0,
        quality_warning: null,
      },
    }),
  );
  await page.route(`**/api/v1/devices/cameras/${deviceId}/performance`, (route) =>
    route.fulfill({
      json: {
        running: true,
        elapsed_s: 2,
        captured: 200,
        processed: 200,
        preview_sent: 50,
        capture_fps: 100,
        processing_fps: 100,
        preview_fps: 25,
        processing_mean_us: 1500,
        driver_gaps: 0,
        pipeline_drops: 0,
        decode_errors: 0,
        // FR-PAR-011: the station found a flickering light.
        flicker: { light_hz: 100, alias_hz: 25, amplitude_pct: 4.24, warn: true },
      },
    }),
  );
  await page.route(`**/api/v1/devices/cameras/${deviceId}/preview*`, (route) => {
    previewRequests += 1;
    return route.continue({ url: stream.url });
  });

  await page.goto('/');
  await openSettings(page, 'Camera');
  await page.getByRole('button', { name: 'Start preview' }).click();
  const image = page.getByRole('img', { name: 'Live frame from the selected camera' });
  await expect(image).toBeVisible();
  await expect.poll(() => image.evaluate((element: HTMLImageElement) => element.naturalWidth)).toBe(640);
  const pipelinePerformance = page.getByRole('status', { name: 'Camera pipeline performance' });
  await expect(pipelinePerformance).toContainText('Capture 100.0 fps');
  await expect(pipelinePerformance).toContainText('Vision 100.0 fps');
  await expect(pipelinePerformance).toContainText('Preview 25.0 fps');
  await expect(pipelinePerformance).toContainText('Pipeline drops 0');
  await expect(pipelinePerformance.locator('[data-flicker-warning]')).toHaveText(
    'The light flickers at 100 Hz (4.2 % brightness change). Use flicker-free light, or set Power Line Frequency in the camera controls.',
  );
  // FR-SET-001: the threshold, the target detection and the scale lock are on
  // the Detection page. The preview continues when the group changes.
  await selectSettingsGroup(page, 'Detection');
  await expect(image).toBeVisible();
  // The threshold applies only in Fixed mode and is saved to the station
  // settings without restarting the preview.
  await page.getByLabel('Threshold mode').selectOption('fixed');
  const thresholdSaved = page.waitForRequest(
    (request) =>
      request.url().endsWith('/api/v1/settings/app') &&
      request.method() === 'PATCH' &&
      (request.postDataJSON() as { d1?: { threshold?: number } }).d1?.threshold === 81,
  );
  await page.getByLabel('Dark threshold', { exact: true }).press('ArrowRight');
  await thresholdSaved;
  const stable = await image.evaluate((element: HTMLImageElement) => {
    const source = element.getAttribute('src');
    const startedAt = performance.now();
    return new Promise<boolean>((resolve) => {
      function sample() {
        if (!element.isConnected || element.getAttribute('src') !== source || element.naturalWidth !== 640) {
          resolve(false);
        } else if (performance.now() - startedAt >= 3200) {
          resolve(true);
        } else {
          requestAnimationFrame(sample);
        }
      }
      sample();
    });
  });
  expect(stable).toBe(true);
  expect(previewRequests).toBe(1);
  const originalImage = await image.elementHandle();
  if (!originalImage) throw new Error('Preview image missing');
  await page.getByRole('button', { name: 'Find target' }).click();
  await expect(page.locator('.detection-result')).toContainText('90% confidence');
  expect(await originalImage.evaluate((element) => element.isConnected)).toBe(true);
  expect(previewRequests).toBe(1);
  await page.getByRole('button', { name: 'Lock scale' }).click();
  await expect(page.locator('.scale-lock-value')).toContainText('2.000 px/mm');
  expect(await originalImage.evaluate((element) => element.isConnected)).toBe(true);
  expect(previewRequests).toBe(1);
  await page.getByRole('button', { name: 'Stop preview' }).click();
  await expect(image).toHaveCount(0);
  await page.getByRole('button', { name: 'Start preview' }).click();
  await expect.poll(() => previewRequests).toBe(2);
  await expect.poll(() => image.evaluate((element: HTMLImageElement) => element.naturalWidth)).toBe(640);
  await page.getByRole('button', { name: 'Stop preview' }).click();
  // The other tests of this worker use the same station. The FR-UI-008 test
  // counts its changed settings.
  const reset = await page.request.patch('/api/v1/settings/app', {
    data: { d1: { threshold_mode: null, threshold: null } },
  });
  expect(reset.ok()).toBe(true);
  stream.close();
});

test('FR-SHOT-001 configures native threshold capture and keeps it active across views', async ({ page }) => {
  const config = { device_id: 'default', threshold_dbfs: -30, refractory_ms: 500, av_offset_ms: 0 };
  let current = {
    running: false,
    config,
    sample_rate: 48000,
    captured_samples: 48000,
    dropped_samples: 0,
    candidates: 1,
    level_dbfs: -20,
  };
  await page.route('**/api/v1/devices/audio', (route) =>
    route.fulfill({ json: [{ id: 'default', name: 'Test station microphone' }] }),
  );
  await page.route('**/api/v1/audio', (route) => route.fulfill({ json: current }));
  await page.route('**/api/v1/audio/start', (route) => {
    current = { ...current, running: true, config: route.request().postDataJSON() as typeof config };
    return route.fulfill({ json: current });
  });
  await page.route('**/api/v1/audio/stop', (route) => {
    current = { ...current, running: false };
    return route.fulfill({ json: current });
  });
  // The page stores each change at once (FR-SHOT-013). The mock takes the
  // patch, so the settings of this shared station do not change. Its answers
  // have the complete settings, as the ones of the station.
  const document = (await (await page.request.get('/api/v1/settings/app')).json()) as {
    settings: { audio: object; av_offset_us: number };
  };
  await page.route('**/api/v1/settings/app', (route) => {
    if (route.request().method() !== 'PATCH') return route.fulfill({ json: document });
    const patch = route.request().postDataJSON() as {
      audio?: { abs_threshold_db?: number; refractory_ms?: number };
      av_offset_us?: number;
    };
    current = {
      ...current,
      config: {
        ...current.config,
        threshold_dbfs: patch.audio?.abs_threshold_db ?? current.config.threshold_dbfs,
        refractory_ms: patch.audio?.refractory_ms ?? current.config.refractory_ms,
        av_offset_ms:
          patch.av_offset_us === undefined ? current.config.av_offset_ms : patch.av_offset_us / 1000,
      },
    };
    document.settings = {
      ...document.settings,
      ...patch,
      audio: { ...document.settings.audio, ...patch.audio },
    };
    return route.fulfill({ json: document });
  });
  await page.goto('/');
  await openSettings(page, 'Sound');
  await expect(page.getByRole('button', { name: 'Start capture' })).toBeEnabled();
  await page.getByLabel('Threshold (dBFS)').press('ArrowRight');
  await page.getByLabel('Refractory (ms)').fill('750');
  await page.getByLabel('A/V offset (ms)').fill('-12.5');
  await page.getByLabel('A/V offset (ms)').press('Enter');
  // The station has the values before the capture starts.
  await expect
    .poll(() => current.config)
    .toMatchObject({ threshold_dbfs: -29, refractory_ms: 750, av_offset_ms: -12.5 });
  await page.getByRole('button', { name: 'Start capture' }).click();
  await expect(page.getByRole('status', { name: 'Station audio diagnostics' })).toContainText('CAPTURING');
  expect(current.config.threshold_dbfs).toBe(-29);
  expect(current.config.refractory_ms).toBe(750);
  expect(current.config.av_offset_ms).toBe(-12.5);
  await page.getByRole('tab', { name: 'Live' }).click();
  expect(current.running).toBe(true);
  await openSettings(page, 'Sound');
  await page.getByRole('button', { name: 'Stop capture' }).click();
  await expect(page.getByRole('status', { name: 'Station audio diagnostics' })).toContainText('STOPPED');
});

test('FR-SES-001 a new session starts with the camera, and the dialog names what is missing', async ({
  page,
}) => {
  // The camera has a problem, the microphone is ready, the target has no calibration.
  await page.route('**/api/v1/readiness?*', (route) =>
    route.fulfill({
      json: {
        camera: {
          status: 'fail',
          device_id: null,
          link: null,
          requested_fps: null,
          delivered_fps: null,
          rate_high: false,
        },
        microphone: { status: 'ok', device_id: 'mic', link: 'connected' },
        calibration: { status: 'fail', warnings: [{ kind: 'missing' }], age_days: null, max_age_days: 30 },
        disk: { status: 'ok', free_bytes: 1e10, min_free_bytes: 5e8 },
      },
    }),
  );
  await page.goto('/');
  await page.getByRole('button', { name: 'New session' }).click();
  const simulator = page.getByRole('button', { name: 'Simulator' });
  const camera = page.getByRole('button', { name: 'Camera', exact: true });
  await expect(camera).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByText(/shot time is approximate until you do the A\/V tap test/i)).toBeVisible();
  const missing = page.getByRole('status', { name: 'Missing for a camera session' });
  await expect(missing.getByRole('listitem')).toHaveCount(2);
  await expect(missing.getByRole('button', { name: 'Select camera' })).toBeVisible();

  // The simulator needs no camera setup.
  await simulator.click();
  await expect(simulator).toHaveAttribute('aria-pressed', 'true');
  await expect(missing).toHaveCount(0);

  // The next dialog starts with the camera again.
  await page.getByRole('button', { name: 'Cancel' }).click();
  await page.getByRole('button', { name: 'New session' }).click();
  await expect(camera).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('form', { name: 'New session' }).getByLabel('Target').selectOption('issf_50m_rifle');
  await missing.getByRole('button', { name: 'Calibrate' }).click();
  await expect(page.getByRole('form', { name: 'New session' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Start wizard' })).toBeVisible();
  // The calibration is for the target of the dialog, also after another view.
  await expect(page.locator('#scale-target')).toHaveValue('issf_50m_rifle');
  await page.getByRole('tab', { name: 'Live', exact: true }).click();
  await openSettings(page, 'Calibration');
  await expect(page.locator('#scale-target')).toHaveValue('issf_50m_rifle');
});

test('FR-SET-014 the calibration and the readiness start with the target in use', async ({
  page,
  request,
}) => {
  const checked: (string | null)[] = [];
  page.on('request', (sent) => {
    const url = new URL(sent.url());
    if (url.pathname === '/api/v1/readiness') checked.push(url.searchParams.get('target_id'));
  });
  await request.post('/api/v1/session', {
    data: {
      title: 'Rifle',
      target_id: 'issf_10m_air_rifle',
      input_mode: 'simulator',
      preset: 'free_training',
    },
  });
  await endRunningSession(request);
  await page.goto('/');
  await openSettings(page, 'Calibration');
  const target = page.locator('#scale-target');
  await expect(target).toHaveValue('issf_10m_air_rifle');
  await expect.poll(() => checked.at(-1)).toBe('issf_10m_air_rifle');

  // A cancelled session leaves the station without a session, as after a
  // start. The last session of this browser then gives the target.
  await request.post('/api/v1/session', {
    data: {
      title: 'Cancelled',
      target_id: 'issf_10m_air_pistol',
      input_mode: 'simulator',
      preset: 'issf_10m_ap_qualification',
    },
  });
  await expect(target).toHaveValue('issf_10m_air_pistol');
  const cancelled = await request.post('/api/v1/session/action', { data: { name: 'session.cancel' } });
  expect(cancelled.ok()).toBe(true);
  await page.evaluate(() =>
    window.localStorage.setItem(
      'oosst.v1.view.live.last_session',
      JSON.stringify({
        title: 'Smallbore',
        targetId: 'issf_50m_rifle',
        presetId: 'free_training',
        defaultPreset: 'free_training',
        shooterId: '',
        disciplineId: '',
      }),
    ),
  );
  await page.reload();
  await expect(target).toHaveValue('issf_50m_rifle');
  await expect.poll(() => checked.at(-1)).toBe('issf_50m_rifle');
});

test('FR-SES-001 camera sessions require a selected scale calibration', async ({ request }) => {
  const settings = (await (await request.get('/api/v1/settings')).json()) as {
    selected_device_id: string | null;
    calibrations: Record<string, unknown>;
  };
  // An earlier test can store a scale for a target of this shared station.
  // The rule is per camera and target, so use a target without a scale.
  const target = [
    'issf_10m_air_pistol',
    'issf_10m_air_rifle',
    'issf_25m_precision_pistol',
    'issf_50m_rifle',
  ].find((id) => !Object.hasOwn(settings.calibrations, `${settings.selected_device_id}|${id}`));
  expect(target, 'a target without a stored scale').toBeDefined();
  const response = await request.post('/api/v1/session', {
    data: { title: 'Uncalibrated camera', target_id: target, input_mode: 'camera' },
  });
  expect(response.status()).toBe(409);
});

// docs/13 §4: the dialog selects shooter, equipment and discipline, and
// has no fire mode (FR-SHOT-015). Archived shooters are hidden; the current
// equipment is preselected.
test('FR-SES-001 new session dialog takes shooter, equipment and discipline, and no fire mode', async ({
  page,
  request,
}) => {
  const suffix = randomUUID().slice(0, 8);
  const shooter = (await (
    await request.post('/api/v1/shooters', { data: { name: `Ana ${suffix}` } })
  ).json()) as {
    id: string;
  };
  const archived = (await (
    await request.post('/api/v1/shooters', { data: { name: `Old ${suffix}` } })
  ).json()) as {
    id: string;
  };
  await request.patch(`/api/v1/shooters/${archived.id}`, { data: { archived: true } });
  const { current_id: currentId } = (await (await request.get('/api/v1/equipment')).json()) as {
    current_id: string;
  };

  await page.goto('/');
  await page.getByRole('button', { name: 'New session' }).click();
  const dialog = page.getByRole('form', { name: 'New session' });
  await dialog.getByText('More details').click();
  const shooterSelect = dialog.getByLabel('Shooter');
  await expect(shooterSelect.locator('option', { hasText: `Ana ${suffix}` })).toHaveCount(1);
  await expect(shooterSelect.locator('option', { hasText: `Old ${suffix}` })).toHaveCount(0);
  await expect(dialog.getByLabel('Equipment profile')).toHaveValue(currentId);
  await shooterSelect.selectOption(shooter.id);
  await dialog.getByLabel('Discipline').selectOption('25m_center_fire_pistol');
  // The discipline sets the target.
  await expect(dialog.getByLabel('Target')).toHaveValue('issf_25m_precision_pistol');
  // The station labels each shot live or dry, so the dialog has no fire mode.
  await expect(dialog.getByLabel('Fire mode')).toHaveCount(0);
  await dialog.getByRole('button', { name: 'Simulator' }).click();
  await dialog.getByRole('button', { name: 'Create session' }).click();
  await expect(page.getByText('RUNNING')).toBeVisible();

  const session = (await (await request.get('/api/v1/session')).json()) as {
    session_id: string;
    shooter_id: string;
    discipline_id: string;
    fire_mode: string | null;
    target_id: string;
  };
  // The session fire mode comes from its shots (FR-SHOT-015): none yet.
  expect(session).toMatchObject({
    shooter_id: shooter.id,
    discipline_id: '25m_center_fire_pistol',
    fire_mode: null,
    target_id: 'issf_25m_precision_pistol',
  });
  const row = (await (await request.get(`/api/v1/sessions/${session.session_id}`)).json()) as {
    shooter_id: string;
    fire_mode: string | null;
  };
  expect(row).toMatchObject({ shooter_id: shooter.id, fire_mode: null });
  await page.getByRole('button', { name: 'End session' }).click();
  await expect(page.getByText('ENDED', { exact: true })).toBeVisible();
});

test('M0 serves the settings JSON Schema with appendix-A metadata', async ({ request }) => {
  const response = await request.get('/api/v1/settings/schema');
  expect(response.ok()).toBe(true);
  const schema = (await response.json()) as {
    $schema: string;
    properties: Record<string, unknown>;
    $defs: Record<string, { properties?: Record<string, Record<string, unknown>> }>;
  };
  expect(schema.$schema).toContain('json-schema.org');
  expect(Object.keys(schema.properties)).toEqual(expect.arrayContaining(['station', 'trace', 'display']));
  const port = schema.$defs.StationSettings.properties?.port;
  expect(port).toMatchObject({ default: 8080, minimum: 1024, maximum: 65535 });
  expect(schema.$defs.StationSettings).toMatchObject({ 'x-scope': 'app', 'x-apply': 'restart' });
});

test('FR-SET-001 app settings patch is validated and persisted', async ({ request }) => {
  const initial = (await (await request.get('/api/v1/settings/app')).json()) as {
    settings: { gate: { min_confidence: number } };
    load_error: string | null;
  };
  expect(initial.load_error).toBeNull();
  const rejected = await request.patch('/api/v1/settings/app', { data: { gate: { min_confidence: 2 } } });
  expect(rejected.status()).toBe(400);
  expect(((await rejected.json()) as { errors: string[] }).errors.join(' ')).toContain('maximum');
  const accepted = await request.patch('/api/v1/settings/app', { data: { gate: { min_confidence: 0.65 } } });
  expect(accepted.ok()).toBe(true);
  const after = (await (await request.get('/api/v1/settings/app')).json()) as typeof initial;
  expect(after.settings.gate.min_confidence).toBe(0.65);
  await request.patch('/api/v1/settings/app', { data: { gate: { min_confidence: null } } });
});

test('FR-SET-004 tracking tolerances are edited in Settings and reach the station', async ({
  page,
  request,
}) => {
  // A failed first run can leave its values in the shared station.
  await request.patch('/api/v1/settings/app', {
    data: { gate: { radius_pct: null }, trace: { gap_break_ms: null } },
  });
  await page.goto('/');
  await openSettings(page, 'Detection');
  const panel = page.getByRole('region', { name: 'Tracking and detection' });
  const radius = panel.getByLabel('Radius tolerance (%)');
  await expect(radius).toHaveValue('20');
  await expect(radius).toHaveAttribute('max', '50');
  // FR-DET-008: the jump tolerance is in % of the image width; the unit shows next to the input.
  const jump = panel
    .locator('.settings-field')
    .filter({ has: page.locator('[data-setting-key="gate.jump_pct"]') });
  await expect(jump.locator('.settings-field-unit')).toHaveText('% of image width');
  await expect(panel.getByLabel('Jump tolerance')).toHaveValue('3');
  // FR-SET-001: no Apply button; a valid value applies when the field loses the focus.
  await expect(panel.getByRole('button', { name: /^Apply/ })).toHaveCount(0);
  await radius.fill('15');
  await panel.getByLabel('Automatic gap bridging').uncheck();
  const gap = panel.getByLabel('Bridge gaps up to (ms)');
  await gap.fill('150');
  await gap.blur();
  type Saved = { settings: { gate: { radius_pct: number }; trace: { gap_break_ms: number | string } } };
  const stored = async () => ((await (await request.get('/api/v1/settings/app')).json()) as Saved).settings;
  await expect.poll(async () => (await stored()).gate.radius_pct).toBe(15);
  await expect.poll(async () => (await stored()).trace.gap_break_ms).toBe(150);
  await panel.getByRole('button', { name: 'Reset to defaults' }).click();
  await expect(radius).toHaveValue('20');
  await expect(panel.getByLabel('Automatic gap bridging')).toBeChecked();
  expect((await stored()).trace.gap_break_ms).toBe('auto');
});

test('FR-SET-004 FR-DET-013 D2 and D3 parameters are edited on the Detection page and read back', async ({
  page,
  request,
}) => {
  await page.goto('/');
  await openSettings(page, 'Detection');
  await openAdvanced(page);
  const form = page.getByRole('form', { name: 'Detector parameters' });
  const rays = form.getByLabel('Rays', { exact: true });
  const contrast = form.getByLabel('Minimum contrast (levels)', { exact: true });
  // Range and default come from the settings schema.
  await expect(rays).toHaveValue('90');
  await expect(rays).toHaveAttribute('min', '24');
  await expect(rays).toHaveAttribute('max', '360');
  await expect(form).toContainText('Default 90. Range 24 to 360.');
  await expect(contrast).toHaveValue('25');
  // FR-SET-001: no Apply button; a valid value applies when the field loses the focus.
  await expect(form.getByRole('button', { name: /^Apply/ })).toHaveCount(0);
  const patches: unknown[] = [];
  page.on('request', (sent) => {
    if (sent.method() === 'PATCH' && sent.url().endsWith('/api/v1/settings/app'))
      patches.push(sent.postDataJSON());
  });
  // A value out of the schema range is not sent.
  await rays.fill('400');
  await rays.blur();
  await expect(form.getByRole('alert')).toHaveText('Enter a value from 24 to 360.');
  expect(patches).toEqual([]);
  await rays.fill('120');
  await contrast.fill('40');
  await contrast.blur();
  await form.getByLabel('Fixed radius', { exact: true }).selectOption('on');
  await expect(form.getByRole('status')).toHaveText(
    'Applied. The station uses these values from the next frame.',
  );
  await expect(rays).toHaveValue('120');
  await expect(contrast).toHaveValue('40');
  await expect.poll(() => patches.length).toBe(3);
  type Saved = { settings: { d2: { rays: number; fixed_radius: string }; d3: { min_contrast: number } } };
  const stored = async () => ((await (await request.get('/api/v1/settings/app')).json()) as Saved).settings;
  await expect
    .poll(async () => {
      const { d2, d3 } = await stored();
      return [d2.rays, d2.fixed_radius, d3.min_contrast];
    })
    .toEqual([120, 'on', 40]);
  // A reload shows the values that the station holds.
  await page.reload();
  await openSettings(page, 'Detection');
  await openAdvanced(page);
  await expect(rays).toHaveValue('120');
  await form.getByRole('button', { name: 'Reset to defaults' }).click();
  await expect(rays).toHaveValue('90');
  await expect(contrast).toHaveValue('25');
  await expect(form.getByLabel('Fixed radius', { exact: true })).toHaveValue('auto');
  const reset = await stored();
  expect(reset.d2.rays).toBe(90);
  expect(reset.d3.min_contrast).toBe(25);
});

test('FR-MET-001 live control-window metrics, AAP cross and live graphs', async ({ page }) => {
  const snapshot = {
    session_id: 'live-metrics-fixture',
    status: 'running',
    title: 'Live metrics',
    target_id: 'issf_10m_air_pistol',
    input_mode: 'simulator',
    elapsed_us: 1_000_000,
    shots: [] as object[],
  };
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: snapshot }));
  await page.route('**/api/v1/history/sessions/**', (route) =>
    route.fulfill({ json: { control_ms: 1000, definitions: [], rows: [] } }),
  );
  let send: (event: object) => void = () => {};
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    send = (event) => socket.send(JSON.stringify(event));
    send({ type: 'state', data: snapshot });
  });
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/');
  await page.evaluate(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Live metrics', exact: true })).toBeVisible();
  // 1.2 s stationary at (3, 0) mm, 100 Hz: inside the AP 10.0 zone.
  for (let index = 0; index <= 120; index += 1)
    send({ type: 'aim', seq: index + 1, t_us: 1_000_000 + index * 10_000, data: { x_mm: 3, y_mm: 0 } });
  const canvas = page.locator('canvas.target-canvas');
  await expect(canvas).toHaveAttribute('data-trace-points', '121');
  const panel = page.getByRole('region', { name: 'Live control time metrics' });
  await expect(panel.locator('[data-metric="p10_0"]')).toContainText('100');
  await expect(panel.locator('[data-metric="speed"]')).toContainText('0.0');
  await expect(panel.locator('[data-metric="aap_dev"]')).toContainText('--');
  await expect(canvas).toHaveAttribute('data-aap-x', '3');
  await expect(page.getByRole('region', { name: 'Live distance and speed graphs' })).toHaveAttribute(
    'data-graph-points',
    '121',
  );
  // The yellow band follows the control time.
  await panel.getByLabel('Control time').selectOption('2000');
  await expect(page.locator('[aria-label="Trace colour legend"]')).toContainText('-2 to -0.25 s');
  // A shot scored at (5, 0): metrics freeze at the shot, AAP→shot = 2 mm.
  const shot = {
    t_us: 2_200_000,
    number: 1,
    x_mm: 5,
    y_mm: 0,
    score_int: 10,
    score_tenths: 104,
    inner_ten: false,
  };
  send({ type: 'shot', seq: 1, t_us: shot.t_us, data: shot });
  // The live panel shows the padded display number of the shot table.
  await expect(panel).toContainText('AT SHOT 01');
  await expect(panel.locator('[data-metric="aap_dev"]')).toContainText('2.00');
  // A rejected audio trigger is shown with its reason (A10).
  send({
    type: 'trigger',
    seq: 1,
    t_us: 2_250_000,
    data: { accepted: false, reason: 'Target not visible at trigger', level_dbfs: -12.5 },
  });
  await expect(page.getByRole('status', { name: 'Rejected shot trigger' })).toContainText(
    'Target not visible at trigger',
  );
  // A broadcast shot correction moves the live trace (FR-CAL-014).
  send({ type: 'correction', seq: 2, t_us: 2_300_000, data: { dx_mm: 1, dy_mm: 0, from_us: null } });
  await expect(canvas).toHaveAttribute('data-aap-x', '4');
  // Session statistics are available beside the live target.
  await page.getByRole('tab', { name: 'Statistics' }).click();
  await expect(page.getByRole('figure', { name: 'Score trend' })).toBeVisible();
  await page.getByRole('tab', { name: /^Shots/ }).click();
  // Older trace history can be dropped from the display.
  await page.locator('.display-options > summary').click();
  await page.getByLabel('Max trace length (s)', { exact: true }).fill('0.5');
  await expect(canvas).toHaveAttribute('data-max-trace-s', '0.5');
  await page.locator('.display-options > summary').click();
  // Metrics, graphs and controls fit the viewport without page scrolling.
  expect(await page.evaluate(() => document.documentElement.scrollHeight <= window.innerHeight)).toBe(true);
  await expect(page.getByRole('button', { name: 'Simulate shot', exact: true })).toBeInViewport();
  await expect(panel).toBeInViewport();
});

test('FR-MET-005 session statistics dashboard matches the recorded shots in History', async ({
  page,
  request,
}, testInfo) => {
  test.setTimeout(90_000);
  const created = await request.post('/api/v1/session', {
    data: { title: 'Statistics dashboard test', target_id: 'issf_10m_air_pistol', input_mode: 'simulator' },
  });
  expect(created.ok()).toBe(true);
  const session = (await created.json()) as { session_id: string };
  // Free training starts when it is created (preset `start: auto`).
  expect(((await (await request.get('/api/v1/session')).json()) as { status: string }).status).toBe(
    'running',
  );
  type LiveShot = { number: number; score_int: number; score_tenths: number; inner_ten: boolean };
  const liveShots = async () =>
    ((await (await request.get('/api/v1/session')).json()) as { shots: LiveShot[] }).shots;
  // The simulator fires in the hold of each 11 s cycle. A manual shot can hit
  // the approach, far from the centre and without the trace of the last second.
  await expect
    .poll(async () => (await liveShots()).length, { timeout: 60_000, intervals: [250] })
    .toBeGreaterThanOrEqual(3);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
  const shots = await liveShots();
  const liveTotal = shots.reduce((sum, shot) => sum + shot.score_tenths, 0);

  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: /Statistics dashboard test/ }).click();
  await expect(page.getByRole('heading', { name: 'Statistics dashboard test', exact: true })).toBeVisible();
  const dashboard = page.getByRole('region', { name: 'Session statistics dashboard' });
  await expect(dashboard).toHaveAttribute('data-shots', String(shots.length));
  // History shows the session values only in the info panel (FR-PAR-007).
  await expect(dashboard.locator('[data-info="total"] dd')).toContainText((liveTotal / 10).toFixed(1));
  await expect(dashboard.locator('[data-info="inner_tens"] dd')).toContainText(
    String(shots.filter((shot) => shot.inner_ten).length),
  );
  for (const histogram of ['Rings', 'Decimal']) {
    const counts = await dashboard
      .getByRole('figure', { name: histogram, exact: true })
      .locator('[data-count]')
      .evaluateAll((rows) => rows.map((row) => Number(row.getAttribute('data-count'))));
    expect(counts.reduce((sum, count) => sum + count, 0)).toBe(shots.length);
  }
  for (const ring of [10, 9, 8, 7]) {
    await expect(dashboard.locator(`[aria-label="Rings"] [data-bucket="${ring}"]`)).toHaveAttribute(
      'data-count',
      String(shots.filter((shot) => shot.score_int === ring).length),
    );
  }
  const seriesRows = dashboard.getByRole('table', { name: 'Series statistics' }).locator('tbody tr');
  await expect(seriesRows).toHaveCount(Math.ceil(shots.length / 10));
  await expect(seriesRows.first().locator('td').nth(2)).toHaveText((liveTotal / 10).toFixed(1));
  await expect(dashboard.getByRole('figure', { name: 'Score trend' })).toHaveAttribute(
    'data-trend-points',
    String(shots.length),
  );
  await expect(
    dashboard.getByRole('img', { name: 'Score trend plotted data' }).locator('canvas'),
  ).toBeVisible();
  const metricTable = dashboard.getByRole('table', { name: 'Metric averages' });
  await expect(metricTable.locator('tr[data-metric="l_mm"]')).toBeVisible();
  await expect(metricTable.locator('tr[data-metric="da_mm"] td').last()).toHaveText(String(shots.length));
  // The best-shot link selects that shot's replay.
  await dashboard.locator('[data-info="best"] button').click();
  await expect(page.getByRole('heading', { name: /^Shot \d+ replay$/ })).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath('session-statistics.png'), fullPage: true });
  await page.setViewportSize({ width: 390, height: 844 });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await page.screenshot({ path: testInfo.outputPath('session-statistics-mobile.png'), fullPage: true });
  const detail = (await (await request.get(`/api/v1/history/sessions/${session.session_id}`)).json()) as {
    analysis: { total_tenths: number };
  };
  expect(detail.analysis.total_tenths).toBe(liveTotal);
});

interface DetectorSettingsDoc {
  fusion: string;
  primary: string;
  consensus_set: string[];
  cascade_refine: boolean;
  cascade_fallback: boolean;
}

async function appSettings(request: import('@playwright/test').APIRequestContext) {
  return (
    (await (await request.get('/api/v1/settings/app')).json()) as {
      settings: { d1: { threshold: number; threshold_mode: string }; detector: DetectorSettingsDoc };
    }
  ).settings;
}

test('FR-SET-004 fixed dark threshold has a slider, a numeric input and a reset', async ({
  page,
  request,
}) => {
  await request.patch('/api/v1/settings/app', { data: { d1: { threshold_mode: null, threshold: null } } });
  await page.goto('/');
  // FR-SET-001: the threshold is on the Detection page, not on the Camera page.
  await openSettings(page, 'Camera');
  await expect(page.getByLabel('Threshold mode')).toBeHidden();
  await selectSettingsGroup(page, 'Detection');
  // Only the Fixed mode uses (and shows) the threshold value.
  await expect(page.getByLabel('Dark threshold', { exact: true })).toHaveCount(0);
  await page.getByLabel('Threshold mode').selectOption('fixed');
  const slider = page.getByLabel('Dark threshold', { exact: true });
  const value = page.getByLabel('Dark threshold value');
  // Range and default come from the settings schema (d1.threshold 0–255, 80).
  await expect(slider).toHaveAttribute('min', '0');
  await expect(slider).toHaveAttribute('max', '255');
  await expect(value).toHaveValue('80');
  await value.fill('123');
  await expect(slider).toHaveValue('123');
  await expect.poll(async () => (await appSettings(request)).d1.threshold).toBe(123);
  // Out-of-range input is kept while typing and clamped on commit.
  await value.fill('999');
  await expect(value).toHaveValue('999');
  await value.press('Enter');
  await expect(value).toHaveValue('255');
  await expect.poll(async () => (await appSettings(request)).d1.threshold).toBe(255);
  // An empty field reverts to the current value on blur.
  await value.fill('');
  await value.blur();
  await expect(value).toHaveValue('255');
  await page.getByRole('button', { name: 'Reset threshold to default' }).click();
  await expect(slider).toHaveValue('80');
  await expect.poll(async () => (await appSettings(request)).d1.threshold).toBe(80);
  expect((await appSettings(request)).d1.threshold_mode).toBe('fixed');
  await page.getByLabel('Threshold mode').selectOption('otsu');
  await expect(slider).toHaveCount(0);
  await expect.poll(async () => (await appSettings(request)).d1.threshold_mode).toBe('otsu');
});

test('FR-DET-005 detection methods panel round-trips the detector settings', async ({ page, request }) => {
  await request.patch('/api/v1/settings/app', { data: { detector: null } });
  await page.goto('/');
  await openSettings(page, 'Detection');
  const panel = page.getByRole('region', { name: 'Detection methods' });
  const detector = async () => (await appSettings(request)).detector;
  await expect(panel.getByRole('radio', { name: /Cascade/ })).toBeChecked();
  const refine = panel.getByRole('checkbox', { name: /Refine with D2/ });
  const fallback = panel.getByRole('checkbox', { name: /Fall back to D3/ });
  await expect(refine).toBeChecked();
  await expect(fallback).toBeChecked();
  await refine.uncheck();
  await expect.poll(async () => (await detector()).cascade_refine).toBe(false);
  await fallback.uncheck();
  await expect.poll(async () => (await detector()).cascade_fallback).toBe(false);

  await panel.getByRole('radio', { name: /Single detector/ }).check();
  await expect.poll(async () => (await detector()).fusion).toBe('single');
  await panel.getByRole('radio', { name: /D3 · circle search/ }).check();
  await expect.poll(async () => (await detector()).primary).toBe('D3');

  await panel.getByRole('radio', { name: /Consensus/ }).check();
  await expect.poll(async () => (await detector()).fusion).toBe('consensus');
  await panel.getByRole('checkbox', { name: /D2 · edge fit/ }).uncheck();
  await expect.poll(async () => (await detector()).consensus_set).toEqual(['D1', 'D3']);
  await panel.getByRole('checkbox', { name: /D1 · threshold blob/ }).uncheck();
  await expect.poll(async () => (await detector()).consensus_set).toEqual(['D3']);
  // The last voter cannot be removed (detector.consensus_set needs one).
  await expect(panel.getByRole('checkbox', { name: /D3 · circle search/ })).toBeDisabled();

  // Changes made through the API show up after a reload.
  await request.patch('/api/v1/settings/app', { data: { detector: { fusion: 'cascade' } } });
  await page.reload();
  await openSettings(page, 'Detection');
  await expect(panel.getByRole('radio', { name: /Cascade/ })).toBeChecked();
  await expect(refine).not.toBeChecked();
  await expect(fallback).not.toBeChecked();

  await panel.getByRole('button', { name: 'Reset to defaults' }).click();
  await expect(refine).toBeChecked();
  await expect(fallback).toBeChecked();
  expect(await detector()).toEqual({
    fusion: 'cascade',
    primary: 'D1',
    consensus_set: ['D1', 'D2', 'D3'],
    cascade_refine: true,
    cascade_fallback: true,
    noise_filter: 'auto',
  });
});

test('FR-SET-004 FR-DET-014 detection methods panel shows the measured cost per detector', async ({
  page,
}) => {
  const deviceId = 'detection-cost-fixture';
  await page.route('**/api/v1/settings', (route) =>
    route.fulfill({
      json: { schema_version: 1, selected_device_id: deviceId, controls: {}, modes: {}, calibrations: {} },
    }),
  );
  await page.route('**/api/v1/devices/cameras', (route) =>
    route.fulfill({
      json: [{ id: deviceId, name: 'Cost fixture', path: '/dev/cost-fixture', available: true }],
    }),
  );
  await page.route(`**/api/v1/devices/cameras/${deviceId}/controls`, (route) => route.fulfill({ json: [] }));
  await page.route(`**/api/v1/devices/cameras/${deviceId}/modes`, (route) =>
    route.fulfill({ json: { id: deviceId, formats: [] } }),
  );
  const method = (runs: number, found: number, used: number, mean_us: number, last: unknown) => ({
    last,
    available: true,
    runs,
    found,
    used,
    mean_us,
    unavailable: 0,
  });
  let polls = 0;
  // Blank paper: each frame has a disc, but the disc is only noise.
  let blankPolls = 0;
  let blank = false;
  await page.route(`**/api/v1/devices/cameras/${deviceId}/performance`, (route) => {
    if (blank) blankPolls += 1;
    else polls += 1;
    return route.fulfill({
      json: {
        running: true,
        // 80 % of the frames since the last poll failed the confidence gate.
        tracker: {
          processed: 200 * (polls + blankPolls),
          valid: 20 * polls,
          rejected: 180 * polls + 200 * blankPolls,
          rej_no_candidate: 11 * polls,
          rej_confidence: 160 * polls + 200 * blankPolls,
          rej_faint: 200 * blankPolls,
          rej_radius: 6 * polls,
          rej_jump: 3 * polls,
          spikes: 7,
          dropped_frames: 0,
          segments: 2,
        },
        elapsed_s: 2,
        captured: 200,
        processed: 200,
        preview_sent: 50,
        capture_fps: 100,
        processing_fps: 100,
        preview_fps: 25,
        processing_mean_us: 1500,
        driver_gaps: 0,
        pipeline_drops: 0,
        decode_errors: 0,
        detection: {
          detector: {
            fusion: 'cascade',
            primary: 'D1',
            consensus_set: ['D1', 'D2', 'D3'],
            cascade_refine: true,
            cascade_fallback: true,
          },
          calls: 200,
          fused: 190,
          mean_us: 640,
          methods: {
            D1: method(200, 180, 180, 210, { calls_ago: 0, result: null }),
            D2: method(190, 190, 190, 380, {
              calls_ago: 0,
              result: { u: 320.14, v: 240.26, r: 45.22, confidence: 0.934 },
            }),
            D3: method(20, 10, 10, 1500, {
              calls_ago: 12,
              result: { u: 321, v: 239, r: 44.9, confidence: 0.61 },
            }),
          },
        },
      },
    });
  });
  await page.goto('/');
  await openSettings(page, 'Detection');
  const cost = page.getByRole('status', { name: 'Detection cost' });
  await expect(cost).toContainText('Measured with cascade D1/D3 → D2 over 200 detection calls');
  await expect(cost).toContainText('640 µs per call');
  await expect(cost.getByRole('row', { name: /D1 · threshold blob/ })).toContainText('100 %');
  await expect(cost.getByRole('row', { name: /D1 · threshold blob/ })).toContainText('210 µs');
  await expect(cost.getByRole('row', { name: /D3 · circle search/ })).toContainText('10 %');
  await expect(cost.getByRole('row', { name: /D3 · circle search/ })).toContainText('1.50 ms');
  // The live result of each detector: centre, radius and confidence.
  const cells = (name: RegExp) => cost.getByRole('row', { name }).getByRole('cell');
  await expect(cells(/D1 · threshold blob/)).toHaveText([
    '100 %',
    '90 %',
    '95 %',
    '210 µs',
    'No disc',
    '--',
    '--',
  ]);
  await expect(cells(/D2 · edge fit/)).toHaveText([
    '95 %',
    '100 %',
    '100 %',
    '380 µs',
    '320.1, 240.3',
    '45.2',
    '0.93',
  ]);
  await expect(cells(/D3 · circle search/)).toHaveText([
    '10 %',
    '50 %',
    '5 %',
    '1.50 ms',
    '321.0, 239.0 12 calls ago',
    '44.9',
    '0.61',
  ]);
  // The rejection rates by reason.
  await expect(page.getByRole('status', { name: 'Tracking diagnostics' })).toContainText(
    'Valid 10.0 % · no disc 5.5 % · confidence 80.0 % · radius 3.0 % · jump 1.5 % · spikes 7 · trace segments 2',
  );
  // Frames failing the confidence gate are called out (audio shots need them).
  await expect(page.getByRole('alert', { name: 'Detection confidence warning' })).toContainText(
    '80 % of frames are below the minimum confidence',
  );
  await expect(page.getByRole('status', { name: 'No target in view' })).toHaveCount(0);
  // Without a target, the light and the confidence limit are not the problem.
  blank = true;
  await expect(page.getByRole('status', { name: 'No target in view' })).toBeVisible();
  await expect(page.getByRole('alert', { name: 'Detection confidence warning' })).toHaveCount(0);
});

test('FR-CAL-011 last shot is adjusted on the target and the calibration change is scoped', async ({
  page,
  request,
}) => {
  test.setTimeout(60_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  const created = await request.post('/api/v1/session', {
    data: { title: 'Shot correction', target_id: 'issf_10m_air_pistol', input_mode: 'simulator' },
  });
  expect(created.ok()).toBe(true);
  // Free training starts when it is created (preset `start: auto`).
  expect(((await (await request.get('/api/v1/session')).json()) as { status: string }).status).toBe(
    'running',
  );
  // Manual shots are refused while the simulated aim is off the target.
  await expect
    .poll(
      async () => {
        await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
        return ((await (await request.get('/api/v1/session')).json()) as { shots: unknown[] }).shots.length;
      },
      { timeout: 20_000, intervals: [300] },
    )
    .toBeGreaterThan(0);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.pause' } })).ok()).toBe(true);
  await page.goto('/');
  await page.getByRole('button', { name: 'Adjust last shot' }).click();
  const bar = page.getByRole('region', { name: 'Shot correction' });
  await expect(bar).toBeVisible();
  // Click the target centre: the corrected position is (0, 0).
  const canvas = page.locator('canvas.target-canvas');
  const box = await canvas.boundingBox();
  if (!box) throw new Error('canvas not laid out');
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await expect
    .poll(async () => Math.abs(Number(await canvas.getAttribute('data-correction-x'))))
    .toBeLessThan(0.5);
  await bar.getByLabel('Nudge step').selectOption('0.5');
  const before = Number(await canvas.getAttribute('data-correction-x'));
  await bar.getByRole('button', { name: 'Nudge right' }).click();
  await expect
    .poll(async () => Number(await canvas.getAttribute('data-correction-x')) - before)
    .toBeCloseTo(0.5, 6);
  const corrected = {
    x: Number(await canvas.getAttribute('data-correction-x')),
    y: Number(await canvas.getAttribute('data-correction-y')),
  };
  await bar.getByRole('button', { name: 'Apply…' }).click();
  const dialog = page.getByRole('form', { name: 'Apply shot correction' });
  await expect(dialog).toContainText('Which shots should the new calibration apply to?');
  await expect(dialog.getByLabel(/Last shot and later shots/)).toBeChecked();
  await dialog.getByLabel(/All shots in this session/).check();
  await dialog.getByRole('button', { name: 'Apply correction' }).click();
  await expect(bar).toHaveCount(0);
  const session = (await (await request.get('/api/v1/session')).json()) as {
    shots: { x_mm: number; y_mm: number; score_tenths: number }[];
    corrections: { scope: string; first_shot: number }[];
  };
  const last = session.shots.at(-1)!;
  expect(last.x_mm).toBeCloseTo(corrected.x, 6);
  expect(last.y_mm).toBeCloseTo(corrected.y, 6);
  expect(last.score_tenths).toBeGreaterThanOrEqual(104);
  expect(session.corrections).toEqual([expect.objectContaining({ scope: 'session', first_shot: 1 })]);
  // The shot table shows the corrected score.
  await expect(page.locator('.shots-section .table-scroll tbody tr').first()).toContainText(
    (last.score_tenths / 10).toFixed(1),
  );
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
});

test('FR-CAL-011 a shot of an ended session is corrected in History with scope whole session', async ({
  page,
  request,
}) => {
  test.setTimeout(90_000);
  await page.setViewportSize({ width: 1440, height: 1000 });
  const created = await request.post('/api/v1/session', {
    data: { title: 'History correction', target_id: 'issf_10m_air_pistol', input_mode: 'simulator' },
  });
  expect(created.ok()).toBe(true);
  const id = ((await created.json()) as { session_id: string }).session_id;
  type StoredShot = { number: number; x_mm: number; y_mm: number; score_tenths: number };
  await expect
    .poll(
      async () => {
        await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
        return ((await (await request.get('/api/v1/session')).json()) as { shots: unknown[] }).shots.length;
      },
      { timeout: 60_000, intervals: [250] },
    )
    .toBeGreaterThanOrEqual(2);
  // The running session is corrected only in Live (A5).
  const refused = await request.post(`/api/v1/sessions/${id}/correct-shot`, {
    data: { shot_number: 1, x_mm: 0, y_mm: 0, scope: 'session' },
  });
  expect(refused.status()).toBe(409);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
  const stored = async () =>
    (
      (await (await request.get(`/api/v1/history/sessions/${id}`)).json()) as {
        snapshot: { shots: StoredShot[] };
      }
    ).snapshot.shots;
  const before = await stored();
  const last = before.at(-1)!;

  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page
    .getByRole('button', { name: /History correction/ })
    .first()
    .click();
  await page.getByRole('button', { name: `Replay shot ${last.number}`, exact: true }).click();
  await expect(page.getByRole('heading', { name: `Shot ${last.number} replay`, exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Adjust shot', exact: true }).click();
  const bar = page.getByRole('region', { name: 'Shot correction' });
  await expect(bar).toContainText(`Correct shot ${last.number}`);
  const canvas = page.locator('canvas.target-canvas');
  await canvas.scrollIntoViewIfNeeded();
  const box = await canvas.boundingBox();
  if (!box) throw new Error('canvas not laid out');
  await page.mouse.click(box.x + box.width / 2 + 20, box.y + box.height / 2 - 10);
  await expect
    .poll(async () => Number(await canvas.getAttribute('data-correction-x')))
    .not.toBeCloseTo(last.x_mm, 2);
  const corrected = {
    x: Number(await canvas.getAttribute('data-correction-x')),
    y: Number(await canvas.getAttribute('data-correction-y')),
  };
  await bar.getByRole('button', { name: 'Apply…' }).click();
  const dialog = page.getByRole('form', { name: 'Apply shot correction' });
  await expect(dialog).toContainText('The live calibration does not change.');
  await dialog.getByLabel(/All shots in this session/).check();
  await expect(dialog).toContainText(`All ${before.length} shots and their traces move by the same offset.`);
  await dialog.getByRole('button', { name: 'Apply correction' }).click();
  await expect(bar).toHaveCount(0);

  // Every shot moves by the same delta, and the core scores it again.
  const after = await stored();
  const dx = corrected.x - last.x_mm;
  const dy = corrected.y - last.y_mm;
  expect(after).toHaveLength(before.length);
  after.forEach((shot, index) => {
    expect(shot.x_mm).toBeCloseTo(before[index].x_mm + dx, 6);
    expect(shot.y_mm).toBeCloseTo(before[index].y_mm + dy, 6);
  });
  const audit = JSON.stringify(await (await request.get(`/api/v1/sessions/${id}/audit`)).json());
  expect(audit).toContain('recalibrate');
  expect(audit).toContain('rescore');
  // The shot table shows the score of the corrected shot.
  await expect(page.locator('.history-shots tbody tr.selected td[data-column="r"] .score-pill')).toHaveText(
    (after.at(-1)!.score_tenths / 10).toFixed(1),
  );
});

// --- M4/M5 session runtime (docs/19 E2E-01, 04, 05, 15) -------------------

type RuntimeShot = {
  id: number;
  number: number;
  status: string;
  kind: string;
  display_number: number | null;
  score_int: number;
  score_tenths: number;
  run?: number;
  series_index?: number | null;
};
type RuntimeSnapshot = {
  session_id: string;
  status: string;
  elapsed_us: number;
  preview: boolean;
  shots: RuntimeShot[];
  summary: {
    by_kind: Record<string, { shots: number; total_int: number; total_tenths: number }>;
    excluded_shots?: number;
  } | null;
  audit: { action: string; shot_id: number }[];
  rejections: Record<string, number>;
  sound_events: { id: number; accepted: boolean; reason: string | null }[];
};

async function runtimeSnapshot(request: APIRequestContext) {
  return (await (await request.get('/api/v1/session')).json()) as RuntimeSnapshot;
}

/** Ends any open session, then creates a running free-training session. */
async function freeTraining(request: APIRequestContext, title: string) {
  await request.post('/api/v1/session/action', { data: { name: 'session.end' } });
  const created = await request.post('/api/v1/session', {
    data: { title, target_id: 'issf_10m_air_pistol', input_mode: 'simulator', preset: 'free_training' },
  });
  expect(created.ok()).toBe(true);
  expect(((await created.json()) as RuntimeSnapshot).status).toBe('running');
}

/** Manual simulated shots until `count` valid shots exist. */
async function shotsUntil(request: APIRequestContext, count: number, timeout: number) {
  await expect
    .poll(
      async () => {
        await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
        return (await runtimeSnapshot(request)).shots.filter((shot) => shot.status === 'valid').length;
      },
      { timeout, intervals: [250] },
    )
    .toBeGreaterThanOrEqual(count);
}

test('E2E-01 FR-SCO-005 ten simulated shots give the shot list, scores and core totals @viewing', async ({
  page,
  request,
}) => {
  test.setTimeout(200_000);
  await freeTraining(request, 'Ten shot test');
  await page.goto('/');
  await shotsUntil(request, 10, 170_000);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.pause' } })).ok()).toBe(true);
  const session = await runtimeSnapshot(request);
  const shots = session.shots.filter((shot) => shot.status === 'valid');
  const practice = session.summary?.by_kind.practice;
  expect(practice?.shots).toBe(shots.length);
  expect(practice?.total_int).toBe(shots.reduce((sum, shot) => sum + shot.score_int, 0));
  expect(practice?.total_tenths).toBe(shots.reduce((sum, shot) => sum + shot.score_tenths, 0));
  expect(shots.map((shot) => shot.display_number)).toEqual(shots.map((_, index) => index + 1));
  await expect(page.locator('.shots-section .table-scroll tbody tr')).toHaveCount(shots.length);
  await expect(page.getByTestId('summary-shots')).toHaveText(String(shots.length));
  await expect(page.getByTestId('summary-total')).toHaveAttribute(
    'data-total-tenths',
    String(practice?.total_tenths),
  );
  for (const shot of shots) {
    await expect(page.locator('.shots-section .table-scroll tbody')).toContainText(
      (shot.score_tenths / 10).toFixed(1),
    );
  }
  // FR-SES-004: the end-of-session summary, then discard with a 10 s undo.
  page.on('dialog', (dialog) => void dialog.accept());
  await page.getByRole('button', { name: 'End session' }).click();
  const summary = page.getByRole('dialog', { name: 'End of session summary' });
  await expect(summary).toBeVisible();
  await expect(summary.locator('[data-kind="practice"]')).toContainText(String(practice?.total_int));
  await summary.getByRole('button', { name: 'Discard session' }).click();
  const toast = page.getByRole('status', { name: 'Session discarded' });
  await expect(toast).toBeVisible();
  // FR-SES-006: a discarded session has no controls that change a shot.
  const edits = page.getByRole('button', { name: /^(Exclude|Delete) shot 1\b|^Adjust last shot$/ });
  await expect(edits).toHaveCount(0);
  await toast.getByRole('button', { name: 'Undo discard' }).click();
  await expect(page.getByText('ENDED', { exact: true })).toBeVisible();
  await expect(edits).toHaveCount(3);
  expect((await runtimeSnapshot(request)).status).toBe('ended');
});

test('FR-HIST-001 FR-SES-004 an open History page follows a discard and its undo', async ({
  page,
  request,
}) => {
  const title = 'Discard with History open';
  await freeTraining(request, title);
  const action = async (name: string, args: object = {}) =>
    expect((await request.post('/api/v1/session/action', { data: { name, args } })).ok(), name).toBe(true);
  await action('session.end');
  await page.goto('/#history');
  const saved = page.locator('.history-library').getByRole('button', { name: new RegExp(title) });
  await expect(saved).toHaveCount(1);
  await action('session.discard', { confirm: true });
  await expect(saved).toHaveCount(0);
  await action('session.discard.undo');
  await expect(saved).toHaveCount(1);
});

test('FR-SES-004 the end-of-session summary shows metric averages and group statistics', async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  await freeTraining(request, 'Summary statistics test');
  await page.goto('/');
  await shotsUntil(request, 3, 60_000);
  page.on('dialog', (dialog) => void dialog.accept());
  await page.getByRole('button', { name: 'End session' }).click();
  const summary = page.getByRole('dialog', { name: 'End of session summary' });
  await expect(summary).toBeVisible();
  const session = await runtimeSnapshot(request);
  const shots = session.shots.filter((shot) => shot.status === 'valid');
  // The station stores the core group analysis of the valid shots.
  const detail = (await (await request.get(`/api/v1/history/sessions/${session.session_id}`)).json()) as {
    analysis: {
      extreme_spread_mm: number;
      mean_radius_mm: number;
      r50_mm: number;
      mpi_x_mm: number;
      mpi_y_mm: number;
    };
  };
  const mm = (value: number) => value.toFixed(1);

  // Group statistics: one row per series, then the session row (docs/12 §7).
  const groups = summary.getByRole('table', { name: 'Group statistics' });
  const seriesCount = new Set(shots.map((shot) => `${shot.kind}|${shot.run}|${shot.series_index}`)).size;
  await expect(groups.locator('tbody tr[data-scope="series"]')).toHaveCount(seriesCount);
  const sessionRow = groups.locator('tbody tr[data-scope="session"]');
  await expect(sessionRow.locator('[data-col="shots"]')).toHaveText(String(shots.length));
  await expect(sessionRow.locator('[data-col="es"]')).toHaveText(mm(detail.analysis.extreme_spread_mm));
  await expect(sessionRow.locator('[data-col="mr"]')).toHaveText(mm(detail.analysis.mean_radius_mm));
  await expect(sessionRow.locator('[data-col="r50"]')).toHaveText(mm(detail.analysis.r50_mm));
  await expect(sessionRow.locator('[data-col="mpi"]')).toHaveText(
    `${mm(detail.analysis.mpi_x_mm)} / ${mm(detail.analysis.mpi_y_mm)}`,
  );
  // With one series, the series row has the session values.
  if (seriesCount === 1) {
    const seriesRow = groups.locator('tbody tr[data-scope="series"]');
    await expect(seriesRow.locator('[data-col="es"]')).toHaveText(mm(detail.analysis.extreme_spread_mm));
    await expect(seriesRow.locator('[data-col="mr"]')).toHaveText(mm(detail.analysis.mean_radius_mm));
  }

  // Metric averages of the session, from the recorded metric rows.
  const metrics = summary.getByRole('table', { name: 'Metric averages' });
  await expect(metrics.locator('tr[data-metric="da_mm"] td').last()).toHaveText(String(shots.length));
  await expect(metrics.locator('tr[data-metric="l_mm"] td').nth(1)).not.toHaveText('--');
  await expect(summary.getByLabel('Trace group statistics')).toHaveAttribute('data-trace-shots', /^\d+$/);
  await summary.getByRole('button', { name: 'Keep session' }).click();
  await expect(summary).toBeHidden();
});

test('E2E-04 FR-SES-006 FR-LIVE-006 undo, restore, delete and promote update totals and the audit log', async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  await freeTraining(request, 'Shot edit test');
  await page.goto('/');
  await shotsUntil(request, 3, 60_000);
  // A second decision in the same trace is refused (not re-armed); it can
  // be promoted from the rejected-shots list.
  const refused = await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
  expect(refused.status()).toBe(409);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.pause' } })).ok()).toBe(true);
  let session = await runtimeSnapshot(request);
  const valid = session.shots.filter((shot) => shot.status === 'valid');
  const total = () => session.summary?.by_kind.practice?.total_tenths ?? 0;
  const before = total();
  const rows = page.locator('.shots-section .table-scroll tbody tr');
  await expect(rows).toHaveCount(valid.length);
  const first = valid[0];
  // Button names carry the shown display number, not the record number.
  await page.getByRole('button', { name: `Delete shot ${first.display_number}`, exact: true }).click();
  await expect(rows).toHaveCount(valid.length - 1);
  session = await runtimeSnapshot(request);
  expect(total()).toBe(before - first.score_tenths);
  expect(session.shots.find((shot) => shot.id === first.id)?.display_number).toBeNull();
  await expect(page.getByTestId('summary-total')).toHaveAttribute('data-total-tenths', String(total()));
  await page.getByLabel('Show deleted').check();
  const deletedRows = page.locator('.shots-section .table-scroll tbody tr[data-status="deleted"]');
  await expect(deletedRows).toHaveCount(1);
  // A deleted row has no display number; its name gives the shot time.
  await deletedRows.getByRole('button', { name: /^Restore deleted shot at \d\d:\d\d\.\d$/ }).click();
  await expect(deletedRows).toHaveCount(0);
  await page.getByRole('button', { name: 'Undo shot' }).click();
  await expect(deletedRows).toHaveCount(1);
  session = await runtimeSnapshot(request);
  expect(session.audit.map((entry) => entry.action)).toEqual(['delete', 'restore', 'undo']);
  const afterUndo = total();
  const rejected = page.getByRole('region', { name: 'Rejected shots' });
  await expect(rejected).toContainText('Not aiming');
  const event = session.sound_events.filter((item) => !item.accepted && item.reason === 'not_aiming').at(-1);
  expect(event).toBeDefined();
  // The engine refuses a promote while paused (session rule): resume first.
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.resume' } })).ok()).toBe(
    true,
  );
  await rejected.getByRole('button', { name: `Promote rejected shot ${event?.id}` }).click();
  await expect(rejected).toContainText('promoted');
  session = await runtimeSnapshot(request);
  expect(session.shots.filter((shot) => shot.status === 'valid')).toHaveLength(valid.length);
  expect(total()).toBeGreaterThanOrEqual(afterUndo);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
});

test('FR-SES-005 an excluded shot stays in the list, leaves the totals and can be included again', async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  const title = 'Exclude shot test';
  await freeTraining(request, title);
  await page.goto('/');
  await shotsUntil(request, 2, 60_000);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.pause' } })).ok()).toBe(true);
  let session = await runtimeSnapshot(request);
  const total = () => session.summary?.by_kind.practice?.total_tenths ?? 0;
  const before = total();
  const shot = session.shots.filter((item) => item.status === 'valid')[0];
  const rows = page.locator('.shots-section .table-scroll tbody tr');
  const count = await rows.count();
  await page
    .getByRole('button', { name: `Exclude shot ${shot.display_number} from statistics`, exact: true })
    .click();
  // The row stays with its number and a clear marker.
  const excluded = page.locator('.shots-section .table-scroll tbody tr[data-status="excluded"]');
  await expect(excluded).toHaveCount(1);
  // The shot stays on the target, and it leaves the group values.
  await page.getByLabel('Show shots').selectOption('session');
  const canvas = page.locator('canvas.target-canvas');
  const all = session.shots.filter((item) => item.status === 'valid').map((item) => item.number);
  await expect(canvas).toHaveAttribute('data-shot-numbers', all.join(','));
  await expect(canvas).toHaveAttribute(
    'data-group-shots',
    all.filter((number) => number !== shot.number).join(','),
  );
  await expect(rows).toHaveCount(count);
  await expect(excluded.locator('.excluded-mark')).toHaveText('Excluded');
  await expect(excluded.locator('.shot-number')).toHaveText(String(shot.display_number).padStart(2, '0'));
  session = await runtimeSnapshot(request);
  expect(total()).toBe(before - shot.score_tenths);
  expect(session.summary?.excluded_shots).toBe(1);
  await expect(page.getByTestId('summary-total')).toHaveAttribute('data-total-tenths', String(total()));
  await excluded
    .getByRole('button', { name: `Include shot ${shot.display_number} in statistics`, exact: true })
    .click();
  await expect(excluded).toHaveCount(0);
  session = await runtimeSnapshot(request);
  expect(total()).toBe(before);
  expect(session.audit.map((entry) => entry.action)).toEqual(['exclude', 'include']);

  // History: the ended session has the same action and keeps the status.
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(title) }).click();
  await expect(page.getByRole('heading', { name: title, exact: true })).toBeVisible();
  const stored = page.locator('.history-shots tbody tr[data-status="excluded"]');
  await page
    .locator('.history-shots')
    .getByRole('button', { name: `Exclude shot ${shot.display_number} from statistics`, exact: true })
    .click();
  await expect(stored).toHaveCount(1);
  await expect(stored.locator('.excluded-mark')).toHaveText('Excluded');
  const detail = (await (await request.get(`/api/v1/history/sessions/${session.session_id}`)).json()) as {
    snapshot: RuntimeSnapshot;
  };
  expect(detail.snapshot.shots.find((item) => item.id === shot.id)?.status).toBe('excluded');
  expect(detail.snapshot.summary?.by_kind.practice?.total_tenths).toBe(before - shot.score_tenths);
  expect(detail.snapshot.audit.map((entry) => entry.action)).toEqual(['exclude', 'include', 'exclude']);
  await stored
    .getByRole('button', { name: `Include shot ${shot.display_number} in statistics`, exact: true })
    .click();
  await expect(stored).toHaveCount(0);
});

test('FR-SES-005 an exclusion in Live gives the other shots their new metrics', async ({ page, request }) => {
  test.setTimeout(120_000);
  await freeTraining(request, 'Exclusion metrics test');
  await page.addInitScript(() =>
    localStorage.setItem('oosst.v1.view.live.columns', JSON.stringify(['p10a0'])),
  );
  await page.goto('/');
  // The automatic shots of the simulator are near the centre.
  const validShots = async () =>
    (await runtimeSnapshot(request)).shots.filter((item) => item.status === 'valid');
  await expect
    .poll(async () => (await validShots()).length, { timeout: 80_000, intervals: [500] })
    .toBeGreaterThanOrEqual(4);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.pause' } })).ok()).toBe(true);
  const session = await runtimeSnapshot(request);
  const valid = await validShots();
  /** The 10a0 of each shot from the stored session, newest first, as the table shows it. */
  const stored = async () => {
    const answer = (await (
      await request.get(`/api/v1/history/sessions/${session.session_id}/metrics?control_ms=1000`)
    ).json()) as { rows: { number: number; metrics: { p10a0: number } }[] };
    return answer.rows.reverse().map((row) => row.metrics.p10a0.toFixed(1));
  };
  const cells = page.locator('.shots-section tbody td[data-column="p10a0"]');
  const before = await stored();
  await expect(cells).toHaveText(before);
  // The exclusion of the outermost shot moves the centre of the group the most.
  const outer = [...valid].sort((a, b) => a.score_tenths - b.score_tenths)[0];
  const action = (name: string) =>
    page.getByRole('button', { name: `${name} shot ${outer.display_number}`, exact: false });
  // The view reads the metrics until 1.5 s after the last shot. The second
  // exclusion comes later, so only the exclusion can cause the read.
  await page.waitForTimeout(2_000);
  await action('Exclude').click();
  await action('Include').click();
  await expect.poll(stored).toEqual(before);
  await expect(cells).toHaveText(before);
  await page.waitForTimeout(1_000);
  await action('Exclude').click();
  await expect.poll(stored).not.toEqual(before);
  await expect(cells).toHaveText(await stored());
});

test('FR-SES-012 the dialog starts with the choices of the last session', async ({ page, request }) => {
  const name = `Mia ${randomUUID().slice(0, 8)}`;
  const shooter = (await (await request.post('/api/v1/shooters', { data: { name } })).json()) as {
    id: string;
  };
  await page.goto('/');
  const open = page.getByRole('button', { name: 'New session' });
  await open.click();
  const dialog = page.getByRole('form', { name: 'New session' });
  await dialog.getByText('More details').click();
  await expect(dialog.getByLabel('Shooter').locator('option', { hasText: name })).toHaveCount(1);
  await dialog.getByLabel('Shooter').selectOption(shooter.id);
  await dialog.getByLabel('Discipline').selectOption('10m_air_rifle');
  await expect(dialog.getByLabel('Target')).toHaveValue('issf_10m_air_rifle');
  await dialog.getByLabel('Session preset').selectOption('drill_shot_after_beep');
  await dialog.getByLabel('Session name').fill('Evening practice');
  await dialog.getByLabel('Notes').fill('Only for this session');
  await dialog.getByRole('button', { name: 'Simulator' }).click();
  await dialog.getByRole('button', { name: 'Create session' }).click();
  await expect(dialog).toBeHidden();
  await endRunningSession(request);

  // Another client uses another target. A reload must not lose the choices.
  await freeTraining(request, 'Other client');
  await endRunningSession(request);
  await page.reload();
  await open.click();
  await expect(dialog.getByLabel('Target')).toHaveValue('issf_10m_air_rifle');
  await expect(dialog.getByLabel('Session preset')).toHaveValue('drill_shot_after_beep');
  await expect(dialog.getByLabel('Session name')).toHaveValue('Evening practice');
  await expect(dialog.getByLabel('Shooter')).toHaveValue(shooter.id);
  await expect(dialog.getByLabel('Discipline')).toHaveValue('10m_air_rifle');
  await expect(dialog.getByLabel('Notes')).toHaveValue('');
  await expect(dialog.getByRole('button', { name: 'Camera', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );

  // An archived shooter is not selected any more.
  await request.patch(`/api/v1/shooters/${shooter.id}`, { data: { archived: true } });
  await page.reload();
  await open.click();
  await expect(dialog.getByLabel('Target')).toHaveValue('issf_10m_air_rifle');
  await expect(dialog.getByLabel('Shooter')).toHaveValue('');
});

test('FR-SES-001 FR-REP-001 the dialog keeps the selected target, and an old link opens no old session', async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  await freeTraining(request, 'Linked session');
  await page.goto('/');
  await shotsUntil(request, 2, 60_000);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
  const linked = await runtimeSnapshot(request);
  await page.getByRole('button', { name: 'Close summary' }).click();
  await page.getByRole('button', { name: 'New session' }).click();
  const dialog = page.getByRole('form', { name: 'New session' });
  const target = dialog.getByLabel('Target');
  await target.selectOption('issf_10m_air_rifle');
  // A change of the metadata sends a new state to each client.
  await request.patch(`/api/v1/sessions/${linked.session_id}`, { data: { title: 'Linked session 2' } });
  await expect(page.getByRole('heading', { name: 'Linked session 2' })).toBeVisible();
  await expect(target).toHaveValue('issf_10m_air_rifle');
  await dialog.getByRole('button', { name: 'Cancel' }).click();

  // Shot 1 opens in History. After a newer session, History opens the newer one.
  await page.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Linked session 2', exact: true })).toBeVisible();
  await page.getByRole('tab', { name: 'Live' }).click();
  await freeTraining(request, 'Newer session');
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
  await page.getByRole('button', { name: 'Close summary' }).click();
  await page.getByRole('tab', { name: 'History' }).click();
  await expect(page.getByRole('heading', { name: 'Newer session', exact: true })).toBeVisible();
  // Another session of the list opens with its last shot.
  await page.getByRole('button', { name: /Linked session 2/ }).click();
  await expect(page.locator('.history-shots tbody tr.selected')).toHaveAttribute(
    'data-number',
    String(linked.shots[linked.shots.length - 1].number),
  );
});

test('FR-SES-005 the selected shot of the target belongs to one session', async ({ page, request }) => {
  test.setTimeout(150_000);
  await freeTraining(request, 'Selected shot, first session');
  await page.goto('/');
  await shotsUntil(request, 2, 60_000);
  await page.getByLabel('Show shots').selectOption('selected');
  await page.getByLabel('Selected shot', { exact: true }).selectOption('1');
  const canvas = page.locator('canvas.target-canvas');
  await expect(canvas).toHaveAttribute('data-shot-numbers', '1');
  // The start of the second session closes the summary of the first one.
  await freeTraining(request, 'Selected shot, second session');
  await shotsUntil(request, 2, 60_000);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.pause' } })).ok()).toBe(true);
  const shots = (await runtimeSnapshot(request)).shots;
  // The target shows the last shot until the user selects a shot again.
  await expect(canvas).toHaveAttribute('data-shot-numbers', String(shots[shots.length - 1].number));
});

test('FR-SES-006 undo renumbers the next shot in every view', async ({ page, request }) => {
  test.setTimeout(150_000);
  const title = 'Renumber after undo test';
  await freeTraining(request, title);
  await page.goto('/');
  await shotsUntil(request, 3, 60_000);
  const validShots = (session: RuntimeSnapshot) => session.shots.filter((shot) => shot.status === 'valid');
  const count = validShots(await runtimeSnapshot(request)).length;
  await page.getByRole('button', { name: 'Undo shot' }).click();
  await expect.poll(async () => validShots(await runtimeSnapshot(request)).length).toBe(count - 1);
  await shotsUntil(request, count, 60_000);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.pause' } })).ok()).toBe(true);
  const session = await runtimeSnapshot(request);
  const newest = validShots(session).at(-1);
  expect(newest).toBeDefined();
  const shown = newest?.display_number ?? 0;
  // The undone shot keeps its record number, so the new shot has a higher one.
  expect(newest?.number).toBeGreaterThan(shown);
  const pad = (value: number) => String(value).padStart(2, '0');
  const labels = session.shots.map((shot) =>
    shot.status === 'deleted' ? '—' : pad(shot.display_number ?? 0),
  );

  const card = page.getByRole('region', { name: 'Last shot and series' });
  await expect(card.locator('.last-shot-number')).toHaveText(`#${pad(shown)}`);
  await expect(card.locator('.series-dot')).toHaveCount(validShots(session).length);
  await expect(
    page.getByRole('region', { name: 'Live control time metrics' }).locator('.live-state'),
  ).toHaveText(`AT SHOT ${pad(shown)}`);
  const numbers = page.locator('.shots-section .table-scroll tbody .shot-number');
  await expect(numbers).toHaveText(
    validShots(session)
      .map((shot) => pad(shot.display_number ?? 0))
      .reverse(),
  );
  await expect(page.getByRole('button', { name: `Delete shot ${shown}`, exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: `Delete shot ${newest?.number}`, exact: true })).toHaveCount(
    0,
  );

  expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
  // A reload skips the end-of-session summary dialog.
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: new RegExp(title) }).click();
  await expect(page.getByRole('heading', { name: title, exact: true })).toBeVisible();
  await expect(page.locator('.history-shots tbody tr td:first-child')).toHaveText(labels);
  await expect(page.getByRole('button', { name: `Replay shot ${shown}`, exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: `Replay shot ${newest?.number}`, exact: true })).toHaveCount(
    0,
  );
});

test('E2E-05 FR-SES-003 FR-SES-010 pause stops the timer and rejects shots with reason paused', async ({
  page,
  request,
}) => {
  await freeTraining(request, 'Pause test');
  await page.goto('/');
  await expect(page.getByText('RUNNING')).toBeVisible();
  await page.getByRole('button', { name: 'Pause session' }).click();
  await expect(page.getByText('PAUSED')).toBeVisible();
  const paused = (await runtimeSnapshot(request)).elapsed_us;
  await page.waitForTimeout(1500);
  expect((await runtimeSnapshot(request)).elapsed_us).toBe(paused);
  const clock = await page.locator('.summary-clock').textContent();
  const shot = await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
  expect(shot.status()).toBe(409);
  expect(await shot.text()).toContain('paused');
  const session = await runtimeSnapshot(request);
  expect(session.shots).toHaveLength(0);
  expect(session.rejections.paused).toBe(1);
  await expect(page.getByRole('region', { name: 'Rejected shots' })).toContainText('Paused');
  await expect(page.locator('.summary-clock')).toHaveText(clock ?? '');
  await page.getByRole('button', { name: 'Resume' }).click();
  await expect
    .poll(async () => (await runtimeSnapshot(request)).elapsed_us, { timeout: 4000 })
    .toBeGreaterThan(paused + 500_000);
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
});

test('E2E-15 FR-PAR-008 preview mode tracks the aim but rejects shots with reason preview', async ({
  page,
  request,
}) => {
  test.setTimeout(60_000);
  await freeTraining(request, 'Preview test');
  await page.goto('/');
  await page.getByRole('button', { name: 'Preview off' }).click();
  await expect(page.getByRole('button', { name: 'Preview on' })).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByText('PREVIEW', { exact: true })).toBeVisible();
  const canvas = page.locator('canvas.target-canvas');
  await expect
    .poll(async () => Number(await canvas.getAttribute('data-trace-points')), { timeout: 15_000 })
    .toBeGreaterThan(5);
  const shot = await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
  expect(shot.status()).toBe(409);
  expect(await shot.text()).toContain('preview');
  await expect(page.getByRole('region', { name: 'Rejected shots' })).toContainText('Preview mode');
  const session = await runtimeSnapshot(request);
  expect(session.preview).toBe(true);
  expect(session.shots).toHaveLength(0);
  expect(session.rejections.preview).toBeGreaterThanOrEqual(1);
  await page.getByRole('button', { name: 'Preview on' }).click();
  await expect(page.getByRole('button', { name: 'Preview off' })).toBeVisible();

  // The station changes the preview only in a session that runs.
  const button = page.getByRole('button', { name: /^Preview (on|off)$/ });
  const flag = page.getByText('PREVIEW', { exact: true });
  const refused: string[] = [];
  page.on('response', (response) => {
    if (response.url().endsWith('/session/action') && !response.ok()) refused.push(response.url());
  });
  await button.click();
  await page.getByRole('button', { name: 'Pause session' }).click();
  await expect(button).toHaveCount(0);
  await expect(flag).toBeVisible();
  await page.keyboard.press('v');
  await page.getByRole('button', { name: 'Resume' }).click();
  await expect(button).toHaveText('Preview on');
  expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
  await expect(flag).toHaveCount(0);
  await expect(button).toHaveCount(0);
  expect(refused).toEqual([]);
});

// Protocol tests (FR-NET-002, FR-NET-009; E2E-02, E2E-03). They are in this
// file because all files share one station: a parallel worker would see the
// session that these tests start.
type AimSamples = Map<number, string>;

/** Records every aim sample and gap message that reaches the page. */
function recordStream(page: Page): { samples: AimSamples; gaps: unknown[] } {
  const samples: AimSamples = new Map();
  const gaps: unknown[] = [];
  page.on('websocket', (socket) =>
    socket.on('framereceived', ({ payload }) => {
      for (const sample of decodeAimFrame(payload) ?? []) {
        samples.set(sample.seq, JSON.stringify([sample.t_us, sample.x_mm, sample.y_mm]));
      }
      if (jsonFrame(payload)?.type === 'gap') gaps.push(jsonFrame(payload));
    }),
  );
  return { samples, gaps };
}

function seqRange(samples: AimSamples): { first: number; last: number; contiguous: boolean } {
  const seqs = [...samples.keys()].sort((a, b) => a - b);
  const first = seqs[0] ?? 0;
  const last = seqs.at(-1) ?? -1;
  return { first, last, contiguous: seqs.length > 0 && last - first + 1 === seqs.length };
}

async function endRunningSession(request: APIRequestContext) {
  const current = (await (await request.get('/api/v1/session')).json()) as { status: string };
  if (current.status === 'running' || current.status === 'paused') {
    expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
  }
}

async function startSimulatedSession(request: APIRequestContext, title: string) {
  await endRunningSession(request);
  const created = await request.post('/api/v1/session', {
    data: { title, target_id: 'issf_10m_air_pistol', input_mode: 'simulator' },
  });
  expect(created.ok()).toBe(true);
  // Free training starts when it is created (preset `start: auto`).
  expect(((await created.json()) as { status: string }).status).toBe('running');
}

test('E2E-02 FR-NET-002 two clients receive identical aim sample sets @viewing', async ({
  browser,
  request,
}) => {
  test.setTimeout(60_000);
  await startSimulatedSession(request, 'Two clients');
  const shooterContext = await browser.newContext();
  const coachContext = await browser.newContext();
  const shooter = await shooterContext.newPage();
  const coach = await coachContext.newPage();
  const shooterStream = recordStream(shooter);
  const coachStream = recordStream(coach);
  await Promise.all([shooter.goto('/'), coach.goto('/')]);
  for (const page of [shooter, coach]) {
    await expect(page.getByText('STATION CONNECTED')).toBeVisible();
    await expect(page.locator('.connection')).toHaveAttribute('data-stream-protocol', 'oosst.v1');
  }
  // At least 10 s of simulator streaming.
  await shooter.waitForTimeout(10_500);
  const a = seqRange(shooterStream.samples);
  const b = seqRange(coachStream.samples);
  expect(a.contiguous && b.contiguous).toBe(true);
  expect(shooterStream.gaps).toEqual([]);
  expect(coachStream.gaps).toEqual([]);
  const from = Math.max(a.first, b.first);
  const to = Math.min(a.last, b.last);
  expect(to - from).toBeGreaterThan(250);
  for (let seq = from; seq <= to; seq += 1) {
    expect(coachStream.samples.get(seq), `aim seq ${seq}`).toBe(shooterStream.samples.get(seq));
  }
  for (const page of [shooter, coach]) {
    await expect(page.locator('.connection')).toHaveAttribute('data-stream-gaps', '0');
    await expect
      .poll(async () => Number(await page.locator('.connection').getAttribute('data-aim-received')))
      .toBeGreaterThan(250);
    await expect
      .poll(async () => Number(await page.locator('canvas.target-canvas').getAttribute('data-trace-points')))
      .toBeGreaterThan(0);
  }
  await shooterContext.close();
  await coachContext.close();
  await endRunningSession(request);
});

test('E2E-03 FR-NET-002 a client resumes after 5 s offline without a missing segment @viewing', async ({
  page,
  request,
}) => {
  test.setTimeout(60_000);
  await startSimulatedSession(request, 'Reconnect');
  const samples: AimSamples = new Map();
  const gaps: unknown[] = [];
  let connections = 0;
  let offlineUntil = 0;
  let closeLive: (() => void) | null = null;
  await page.routeWebSocket('**/api/v1/ws', (ws) => {
    if (Date.now() < offlineUntil) {
      // The station is not reachable: refuse the attempt.
      ws.close();
      return;
    }
    connections += 1;
    const server = ws.connectToServer();
    server.onMessage((message) => {
      for (const sample of decodeAimFrame(message) ?? []) {
        samples.set(sample.seq, JSON.stringify([sample.t_us, sample.x_mm, sample.y_mm]));
      }
      if (jsonFrame(message)?.type === 'gap') gaps.push(jsonFrame(message));
      ws.send(message);
    });
    closeLive = () => {
      server.close();
      ws.close();
    };
  });
  await page.goto('/');
  await expect(page.getByText('STATION CONNECTED')).toBeVisible();
  await expect.poll(() => samples.size).toBeGreaterThan(60);
  offlineUntil = Date.now() + 5_000;
  const before = seqRange(samples).last;
  closeLive?.();
  await expect(page.getByText('RECONNECTING')).toBeVisible();
  await page.waitForTimeout(5_000);
  await expect(page.getByText('STATION CONNECTED')).toBeVisible({ timeout: 10_000 });
  // The replay covers the offline time. Live samples follow.
  await expect.poll(() => seqRange(samples).last, { timeout: 10_000 }).toBeGreaterThan(before + 200);
  const range = seqRange(samples);
  expect(range.contiguous, `aim seqs ${range.first}..${range.last}, ${samples.size} received`).toBe(true);
  expect(gaps).toEqual([]);
  expect(connections).toBeGreaterThanOrEqual(2);
  const status = page.locator('.connection');
  await expect(status).toHaveAttribute('data-stream-gaps', '0');
  expect(Number(await status.getAttribute('data-stream-reconnects'))).toBeGreaterThanOrEqual(1);
  await expect
    .poll(async () => Number(await status.getAttribute('data-aim-last-seq')))
    .toBeGreaterThan(before + 150);
  await endRunningSession(request);
});

test('FR-NET-009 the station refuses foreign Origin and Host headers', async ({ request }) => {
  const foreign = await request.post('/api/v1/session/action', {
    headers: { origin: 'http://evil.example' },
    data: { name: 'session.pause' },
  });
  expect(foreign.status()).toBe(403);
  const rebinding = await request.get('/api/v1/info', { headers: { host: 'attacker.example' } });
  expect(rebinding.status()).toBe(403);
  const diagnostics = (await (await request.get('/api/v1/diagnostics')).json()) as {
    security: { rejected_host: number; rejected_origin: number };
  };
  expect(diagnostics.security.rejected_origin).toBeGreaterThanOrEqual(1);
  expect(diagnostics.security.rejected_host).toBeGreaterThanOrEqual(1);
});

test('FR-DATA-003 a stored session exposes its rows, aim.v1 chunks and the recompute job', async ({
  request,
}) => {
  test.setTimeout(40_000);
  const title = `Storage rows ${Date.now()}`;
  await startSimulatedSession(request, title);
  await expect
    .poll(
      async () =>
        ((await (await request.get('/api/v1/session')).json()) as { elapsed_us: number }).elapsed_us,
      { timeout: 4000 },
    )
    .toBeGreaterThan(1_000_000);
  expect((await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } })).ok()).toBe(true);
  const live = (await (await request.get('/api/v1/session')).json()) as {
    session_id: string;
    shots: { number: number; score_tenths: number }[];
  };
  const recompute = `/api/v1/sessions/${live.session_id}/recompute`;
  // The session actor owns an active session (A5).
  expect((await request.post(recompute)).status()).toBe(409);
  await endRunningSession(request);

  const list = (await (await request.get(`/api/v1/sessions?q=${encodeURIComponent(title)}`)).json()) as {
    sessions: { id: string; status: string }[];
  };
  expect(list.sessions.map((session) => session.id)).toEqual([live.session_id]);
  expect(list.sessions[0].status).toBe('ended');
  const meta = (await (await request.get(`/api/v1/sessions/${live.session_id}`)).json()) as {
    counts: { shots: number; streams: number; phases: number; series: number };
  };
  expect(meta.counts.shots).toBe(live.shots.length);
  // A simulator session without audio stores aim.v1 and sys.perf.v1.
  expect(meta.counts.streams).toBe(2);
  expect(meta.counts.phases).toBeGreaterThanOrEqual(1);
  expect(meta.counts.series).toBeGreaterThanOrEqual(1);
  const shots = (await (await request.get(`/api/v1/sessions/${live.session_id}/shots`)).json()) as {
    number: number;
    score_tenths: number;
    source: string;
    series_id: string | null;
  }[];
  expect(shots[0]).toMatchObject({
    number: 1,
    score_tenths: live.shots[0].score_tenths,
    source: 'simulator',
  });
  expect(shots[0].series_id).not.toBeNull();
  const streams = (await (await request.get(`/api/v1/sessions/${live.session_id}/streams`)).json()) as {
    id: string;
    kind: string;
    chunks: number;
  }[];
  expect(streams.map((stream) => stream.kind).sort()).toEqual(['aim.v1', 'sys.perf.v1']);
  const aim = streams.find((stream) => stream.kind === 'aim.v1')!;
  expect(aim.chunks).toBeGreaterThanOrEqual(1);
  const chunks = await request.get(`/api/v1/sessions/${live.session_id}/streams/${aim.id}/chunks`);
  expect(chunks.headers()['content-type']).toBe('application/vnd.oosst.chunks');
  const body = Buffer.from(await chunks.body());
  expect(body.readUInt32LE(0)).toBeGreaterThan(32);
  expect(body.subarray(4, 8).toString('latin1')).toBe('OSC1');

  const job = (await (
    await request.post(recompute, { data: { params: { control_time_ms: 1000 } } })
  ).json()) as {
    shots: number;
    changed_shots: number[];
  };
  expect(job.shots).toBe(live.shots.length);
  expect(job.changed_shots).toEqual([]);
  const audit = (await (await request.get(`/api/v1/sessions/${live.session_id}/audit`)).json()) as {
    action: string;
  }[];
  expect(audit.map((entry) => entry.action)).toContain('rescore');
  expect((await request.post('/api/v1/sessions/unknown/recompute')).status()).toBe(404);
});

// E2E-13 needs a station with simulated devices (`--simulate`). The test
// starts its own station on its own port and stops it at the end, so the
// shared station of the other tests is not affected.
test('E2E-13 FR-CAP-011 camera disconnect shows a banner, recovers and the session continues', async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 100;
  const base = `http://127.0.0.1:${port}`;
  const id = randomUUID();
  const station = spawn(
    join(process.cwd(), '..', 'target', 'debug', 'oosst-station'),
    [
      '--no-open',
      '--port',
      String(port),
      '--simulate',
      join('..', 'testdata', 'scenarios', 'e2e_disconnect.json'),
    ],
    {
      env: {
        ...process.env,
        OOSST_PORT: String(port),
        OOSST_HISTORY_PATH: join(tmpdir(), `oosst-e2e13-${id}.db`),
        OOSST_SETTINGS_PATH: join(tmpdir(), `oosst-e2e13-${id}.json`),
        OOSST_APP_SETTINGS_PATH: practiceAppSettings(join(tmpdir(), `oosst-e2e13-${id}-app.json`)),
      },
      stdio: 'ignore',
    },
  );
  try {
    await expect
      .poll(async () => (await request.get(`${base}/api/v1/info`).catch(() => null))?.ok() ?? false, {
        timeout: 30_000,
      })
      .toBe(true);
    const info = (await (await request.get(`${base}/api/v1/info`)).json()) as { devices: string };
    expect(info.devices).toBe('simulated');
    const created = await request.post(`${base}/api/v1/session`, {
      data: { title: 'Camera disconnect test', target_id: 'issf_10m_air_pistol', input_mode: 'camera' },
    });
    expect(created.ok()).toBe(true);
    await page.goto(`${base}/`);
    await expect(page.getByText('RUNNING')).toBeVisible();
    await expect(page.locator('[data-footer="devices"]')).toContainText('simulated');
    const shots = async () =>
      ((await (await request.get(`${base}/api/v1/session`)).json()) as { shots: unknown[] }).shots.length;
    // The simulated shooter fires about every 6 s through the camera and audio pipeline.
    await expect.poll(shots, { timeout: 30_000 }).toBeGreaterThanOrEqual(1);
    const injected = await request.post(`${base}/api/v1/simulator/events`, {
      data: { type: 'camera_disconnect', t_s: 0.2, duration_s: 6 },
    });
    expect(injected.ok()).toBe(true);
    const banner = page.locator('.banner').filter({ hasText: 'Camera lost' });
    await expect(banner).toBeVisible({ timeout: 15_000 });
    await expect(page.locator('[data-footer="devices"]')).toBeVisible();
    // The station opens the camera again by itself (docs/14 §10).
    await expect(banner).toBeHidden({ timeout: 30_000 });
    const before = await shots();
    await expect.poll(shots, { timeout: 30_000 }).toBeGreaterThan(before);
    const session = (await (await request.get(`${base}/api/v1/session`)).json()) as { status: string };
    expect(session.status).toBe('running');
    const simulator = (await (await request.get(`${base}/api/v1/simulator`)).json()) as {
      camera: { connected: boolean; disconnects: number };
    };
    expect(simulator.camera.connected).toBe(true);
    expect(simulator.camera.disconnects).toBeGreaterThanOrEqual(1);
  } finally {
    station.kill();
  }
});

test('FR-PAR-019 top bar and History show the lane', async ({ page, request }) => {
  test.setTimeout(60_000);
  const setLane = (lane_name: string | null, lane_number: number) =>
    request.patch('/api/v1/settings/app', { data: { station: { lane_name, lane_number } } });
  try {
    expect((await setLane('Lane A', 3)).ok()).toBe(true);
    const title = `Lane session ${randomUUID().slice(0, 8)}`;
    const created = await request.post('/api/v1/session', {
      data: { title, target_id: 'issf_10m_air_pistol', input_mode: 'simulator' },
    });
    expect(created.ok()).toBe(true);
    const id = ((await created.json()) as { session_id: string }).session_id;
    expect((await request.post('/api/v1/session/action', { data: { name: 'session.end' } })).ok()).toBe(true);
    await page.goto('/');
    const lane = page.getByLabel('Lane', { exact: true });
    await expect(lane).toHaveText('Lane A · 3');
    // A connected client shows a lane change without a reload. A later
    // lane change does not change the lane of the stored session.
    expect((await setLane('Lane B', 4)).ok()).toBe(true);
    await expect(lane).toHaveText('Lane B · 4');
    const detail = (await (await request.get(`/api/v1/history/sessions/${id}`)).json()) as { lane: unknown };
    expect(detail.lane).toEqual({ name: 'Lane A', number: 3 });
    await page.getByRole('tab', { name: 'History' }).click();
    const row = page.getByRole('button', { name: new RegExp(title) }).first();
    await expect(row).toContainText('Lane A · 3');
    await row.click();
    await expect(page.locator('.history-session-heading')).toContainText('Lane A · 3');
  } finally {
    await setLane(null, 1);
  }
});
