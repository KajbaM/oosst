import { expect, test } from '@playwright/test';

// The e2e station may have no microphone, so `/api/v1/audio` is mocked.
// The detection settings use the real `/api/v1/settings/app` endpoint.

interface AppDoc {
  settings: {
    audio: { max_rise_ms: number; preset: string };
    shot: { gates: Record<string, Record<string, boolean>> };
  };
}

test('FR-SHOT-004 noise floor, candidate dots and gate settings per fire mode', async ({ page, request }) => {
  const config = {
    device_id: 'default',
    threshold_dbfs: -30,
    refractory_ms: 500,
    av_offset_ms: 0,
    fire_mode: 'air',
  };
  const status = {
    running: true,
    config,
    sample_rate: 48000,
    level_dbfs: -60,
    peak_hold_dbfs: -12,
    max_dbfs: -12,
    noise_floor_dbfs: -48,
    trigger_dbfs: -28,
    clock: { residual_rms_us: 310, drift_ppm: 12 },
    training_shots: { air: 2, dry: 0, cartridge: 0 },
    fingerprints: { air: null, dry: null, cartridge: null },
    recent_events: [
      {
        id: 2,
        accepted: false,
        reason: 'Peak −27.0 dBFS is 15.0 dB below the recent shots median −12.0 dBFS',
        reason_code: 'relative_level',
        level_dbfs: -27,
        snr_db: 21,
      },
      { id: 1, accepted: true, reason: 'Shot recorded', reason_code: null, level_dbfs: -12, snr_db: 36 },
    ],
  };
  const settings = async () =>
    ((await (await request.get('/api/v1/settings/app')).json()) as AppDoc).settings;
  await page.route('**/api/v1/devices/audio', (route) =>
    route.fulfill({ json: [{ id: 'default', name: 'Test station microphone' }] }),
  );
  await page.route('**/api/v1/audio', (route) => route.fulfill({ json: status }));
  await page.goto('/');
  await page.getByRole('tab', { name: 'Settings' }).click();

  // docs/09 §9: noise floor, effective trigger and candidate dots.
  await expect(page.getByTestId('audio-noise-floor-marker')).toBeAttached();
  await expect(page.getByTestId('audio-trigger-marker')).toBeAttached();
  const readouts = page.getByRole('status', { name: 'Audio peak meter' });
  await expect(readouts).toContainText('Noise floor −48.0 dBFS');
  await expect(readouts).toContainText('Trigger −28.0 dBFS');
  await expect(page.getByRole('status', { name: 'Station audio diagnostics' })).toContainText(
    'Timing: clock model ±0.31 ms',
  );
  const dots = page.getByTestId('audio-candidate-dot');
  await expect(dots).toHaveCount(2);
  await expect(dots.nth(0)).toHaveClass(/accepted/);
  await expect(dots.nth(1)).toHaveClass(/rejected/);
  await expect(dots.nth(1)).toHaveAttribute('title', /REJECTED: Too quiet \(neighbour\).*15\.0 dB below/);
  await expect(page.getByRole('list', { name: 'Recent trigger decisions' })).toContainText(
    'REJECTED · Too quiet (neighbour)',
  );
  await expect(page.getByLabel('Fire mode', { exact: true })).toHaveValue('air');

  // Gate switches and thresholds patch the station settings live.
  const gate = page.getByLabel('cartridge G5');
  await expect(gate).toBeChecked();
  // The box is controlled by the saved settings, so it changes after the PATCH.
  await gate.click();
  await expect(gate).not.toBeChecked();
  await expect.poll(async () => (await settings()).shot.gates.cartridge.G5).toBe(false);
  const rise = page.getByLabel('Max rise (G2) value');
  await rise.fill('4.5');
  await rise.blur();
  await expect.poll(async () => (await settings()).audio.max_rise_ms).toBe(4.5);
  await expect(page.getByLabel('Audio preset')).toHaveValue('custom');
  // Out-of-range text is not sent.
  await rise.fill('99');
  await rise.blur();
  await expect(rise).toHaveValue('4.5');
  expect((await settings()).audio.max_rise_ms).toBe(4.5);
  // A preset forces its gates on and writes its bundle; standard restores the defaults.
  await page.getByLabel('Audio preset').selectOption('live_cartridge');
  await expect(page.getByLabel('dry G7')).toBeChecked();
  await expect(page.getByLabel('dry G7')).toBeDisabled();
  await page.getByLabel('Audio preset').selectOption('standard');
  await expect(page.getByLabel('cartridge G5')).toBeChecked();
  await expect(page.getByLabel('dry G7')).not.toBeChecked();
  const restored = await settings();
  expect(restored.audio.max_rise_ms).toBe(3);
  expect(restored.audio.preset).toBe('standard');
  // "Learn my shot" needs 5 accepted shots of the fire mode.
  await expect(page.getByRole('button', { name: 'Learn my shot (2)' })).toBeDisabled();
});

test('FR-SHOT-009 snippet and fingerprint endpoints report missing data', async ({ request }) => {
  expect((await request.get('/api/v1/audio/snippets/999999')).status()).toBe(404);
  const train = await request.post('/api/v1/audio/fingerprint', { data: { fire_mode: 'dry', n_shots: 5 } });
  expect(train.status()).toBe(409);
  expect((await request.delete('/api/v1/audio/fingerprint/dry')).status()).toBe(404);
  const status = await (await request.get('/api/v1/audio')).json();
  expect(status).toHaveProperty('snippets.policy');
  expect(status).toHaveProperty('fingerprints');
});
