import { expect, test } from '@playwright/test';

/**
 * FR-LIVE-008 (docs/13 §5.1): the on-target glow shows while the aim point
 * is inside the 10.0 zone and `display.on_target_glow` is on, and the live
 * control window shows the running aiming time "Aiming T" from the core
 * live metrics. The stream is mocked, so the test sets the aim points.
 */
test('FR-LIVE-008 on-target glow and running aiming time', async ({ page }) => {
  const snapshot = {
    session_id: 'on-target',
    status: 'running',
    title: 'On-target glow',
    target_id: 'issf_10m_air_pistol',
    input_mode: 'simulator',
    elapsed_us: 0,
    shots: [] as object[],
  };
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: snapshot }));
  await page.route('**/api/v1/settings/trace', (route) => route.fulfill({ json: { outside_hold_ms: 1500 } }));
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
  const canvas = page.locator('canvas.target-canvas');
  let seq = 0;
  const aim = (x_mm: number, y_mm: number) => {
    seq += 1;
    send({ type: 'aim', seq, t_us: seq * 10_000, data: { x_mm, y_mm } });
  };

  // 3 s of aim within ±1 mm of the centre: the glow is on.
  for (let index = 0; index < 300; index += 1) aim(Math.sin(index / 7), Math.cos(index / 5));
  await expect(canvas).toHaveAttribute('data-on-target', 'true');
  // The running aiming time counts the trace in the aiming zone.
  const aiming = page
    .getByRole('region', { name: 'Live control window metrics' })
    .locator('[data-metric="time"]');
  await expect(aiming).not.toHaveText(/^—/);
  const first = Number.parseFloat((await aiming.textContent()) ?? '');
  expect(first).toBeGreaterThan(0);
  for (let index = 0; index < 100; index += 1) aim(Math.sin(index / 7), Math.cos(index / 5));
  await expect.poll(async () => Number.parseFloat((await aiming.textContent()) ?? '')).toBeGreaterThan(first);

  // Outside the 10.0 zone: no glow.
  for (let index = 0; index < 10; index += 1) aim(20, 5);
  await expect(canvas).toHaveAttribute('data-on-target', 'false');

  // With the option off, the glow does not show inside the 10.0 zone.
  await page.locator('.display-options > summary').click();
  await page.getByLabel('On-target glow', { exact: true }).uncheck();
  for (let index = 0; index < 50; index += 1) aim(0.2, -0.3);
  await expect(canvas).toHaveAttribute('data-trace-points', /\d+/);
  await expect(canvas).toHaveAttribute('data-on-target', 'false');
});
