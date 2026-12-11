import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

// The e2e station may have no microphone, so the UI tests mock /api/v1/audio
// (like the FR-SHOT-001 test in live.spec.ts) and the endpoint tests only use
// paths that do not need a running capture.

test('FR-SHOT-013 calibration meter shows peak hold, max and edits the threshold live', async ({ page }) => {
  const config = { device_id: 'default', threshold_dbfs: -30, refractory_ms: 500, av_offset_ms: 0 };
  let current = {
    running: true,
    config,
    sample_rate: 48000,
    captured_samples: 96000,
    dropped_samples: 0,
    candidates: 2,
    level_dbfs: -48,
    peak_hold_dbfs: -12.3,
    peak_hold_window_ms: 1500,
    max_dbfs: -6,
    peak_resets: 0,
  };
  const thresholdRequests: number[] = [];
  await page.route('**/api/v1/devices/audio', (route) =>
    route.fulfill({ json: [{ id: 'default', name: 'Test station microphone' }] }),
  );
  await page.route('**/api/v1/audio', (route) => route.fulfill({ json: current }));
  await page.route('**/api/v1/audio/threshold', (route) => {
    const { threshold_dbfs } = route.request().postDataJSON() as { threshold_dbfs: number };
    expect(route.request().method()).toBe('PUT');
    thresholdRequests.push(threshold_dbfs);
    current = { ...current, config: { ...current.config, threshold_dbfs } };
    return route.fulfill({ json: current });
  });
  await page.route('**/api/v1/audio/peak/reset', (route) => {
    current = { ...current, peak_hold_dbfs: -120, max_dbfs: -120, peak_resets: 1 };
    return route.fulfill({ json: current });
  });
  await page.goto('/');
  await openSettings(page, 'Sound');

  const readouts = page.getByRole('status', { name: 'Audio peak meter' });
  await expect(readouts).toContainText('Peak (1.5 s) −12.3 dBFS');
  await expect(readouts).toContainText('Max −6.0 dBFS');
  await expect(page.getByTestId('audio-peak-hold-marker')).toBeVisible();
  await expect(page.getByRole('status', { name: 'Threshold calibration hint' })).toHaveText(
    'Peak −12.3 dBFS is 17.7 dB above threshold.',
  );

  // Restart-only settings stay locked while capturing; the threshold does not.
  await expect(page.getByLabel('Refractory (ms)')).toBeDisabled();
  const slider = page.getByLabel('Threshold (dBFS)');
  const numeric = page.getByLabel('Threshold value (dBFS)');
  await expect(slider).toBeEnabled();
  await expect(slider).toHaveAttribute('min', '-80');
  await expect(slider).toHaveAttribute('max', '0');
  await numeric.fill('-21');
  await expect.poll(() => thresholdRequests.at(-1)).toBe(-21);
  await expect(slider).toHaveValue('-21');
  await expect(page.getByRole('status', { name: 'Threshold calibration hint' })).toHaveText(
    'Peak −12.3 dBFS is 8.7 dB above threshold.',
  );
  // Out-of-range text is not sent.
  const sent = thresholdRequests.length;
  await numeric.fill('-95');
  await page.waitForTimeout(300);
  expect(thresholdRequests.length).toBe(sent);
  await numeric.blur();
  await expect(numeric).toHaveValue('-21');
  await slider.press('ArrowRight');
  await expect.poll(() => thresholdRequests.at(-1)).toBe(-20);

  await page.getByRole('button', { name: 'Reset peak' }).click();
  await expect(readouts).toContainText('Peak (1.5 s) -inf dBFS');
  await expect(readouts).toContainText('Max -inf dBFS');
  await expect(page.getByTestId('audio-peak-hold-marker')).toHaveCount(0);
  await expect(page.getByRole('status', { name: 'Threshold calibration hint' })).toHaveText(
    'No signal in the peak-hold window.',
  );
});

test('FR-SHOT-013 live threshold and peak reset need a running capture', async ({ request }) => {
  const status = await request.get('/api/v1/audio');
  expect(status.ok()).toBe(true);
  test.skip((await status.json()).running === true, 'station microphone capture is already running');
  const threshold = await request.put('/api/v1/audio/threshold', { data: { threshold_dbfs: -20 } });
  expect(threshold.status()).toBe(409);
  const reset = await request.post('/api/v1/audio/peak/reset');
  expect(reset.status()).toBe(409);
});

test('FR-SET-010 diagnostics endpoint aggregates station health', async ({ request }) => {
  const response = await request.get('/api/v1/diagnostics');
  expect(response.ok()).toBe(true);
  const doc = (await response.json()) as Record<string, Record<string, unknown>>;
  expect(doc.schema).toBe('oosst.diagnostics.v1');
  const info = (await (await request.get('/api/v1/info')).json()) as { version: string };
  expect(doc.station.version).toBe(info.version);
  expect(typeof doc.station.core_version).toBe('string');
  expect(['debug', 'release']).toContain(doc.station.build_profile);
  expect(doc.station.uptime_s).toBeGreaterThan(0);
  expect(doc.session.available).toBe(true);
  expect(typeof doc.session.status).toBe('string');
  expect(typeof doc.stream.clients_connected).toBe('number');
  expect(typeof doc.stream.lagged_events).toBe('number');
  expect(doc.audio).toHaveProperty('running');
  expect(doc.history.available).toBe(true);
  expect(doc.history.errors).toBe(0);
  expect(doc.settings).toHaveProperty('app_load_error');
});

test('FR-SET-010 diagnostics tab shows station sections', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('tab', { name: 'Diagnostics' }).click();
  await expect(page.getByRole('heading', { name: 'Diagnostics', level: 1 })).toBeVisible();
  for (const section of ['Station', 'Stream', 'History', 'Browser'])
    await expect(page.getByRole('region', { name: `${section} diagnostics` })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Copy diagnostics' })).toBeVisible();
});
