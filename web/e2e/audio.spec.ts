import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

// The e2e station may have no microphone, so `/api/v1/audio` is mocked.
// The detection settings use the real `/api/v1/settings/app` endpoint.

interface AppDoc {
  settings: {
    audio: { max_rise_ms: number; preset: string };
    shot: { gates: Record<string, boolean> };
  };
}

test('FR-SHOT-004 FR-SET-003 FR-CAP-010 noise floor, candidate dots and gate settings', async ({
  page,
  request,
}) => {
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
    // FR-CAP-010: a stereo input; `max` uses the louder second channel.
    input_channels: 2,
    channel_mode: 'max',
    selected_channel: 1,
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
  await openSettings(page, 'Sound');

  // FR-CAP-010 (docs/09 §2): the channel choice of the stereo input.
  await expect(page.getByTestId('audio-channel-choice')).toHaveText('STEREO · CHANNEL 2');
  await expect(page.getByLabel('Channel of a stereo input')).toBeVisible();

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
  const gate = page.getByLabel('G5', { exact: true });
  await expect(gate).toBeChecked();
  // The box is controlled by the saved settings, so it changes after the PATCH.
  await gate.click();
  await expect(gate).not.toBeChecked();
  await expect.poll(async () => (await settings()).shot.gates.relative_level).toBe(false);
  const rise = page.getByLabel('Max rise (G2) (ms)');
  await rise.fill('4.5');
  await rise.blur();
  await expect.poll(async () => (await settings()).audio.max_rise_ms).toBe(4.5);
  await expect(page.getByLabel('Audio preset')).toHaveValue('custom');
  // Out-of-range text shows its problem and is not sent.
  await rise.fill('99');
  await rise.blur();
  await expect(rise).toHaveAttribute('aria-invalid', 'true');
  expect((await settings()).audio.max_rise_ms).toBe(4.5);
  // A preset forces its gates on and writes its bundle; standard restores the defaults.
  await page.getByLabel('Audio preset').selectOption('live_cartridge');
  await expect(page.getByLabel('G7', { exact: true })).toBeChecked();
  await expect(page.getByLabel('G7', { exact: true })).toBeDisabled();
  await page.getByLabel('Audio preset').selectOption('standard');
  await expect(page.getByLabel('G5', { exact: true })).toBeChecked();
  // G7 (recoil) is on by default since 2026-12-16 (FR-SHOT-004).
  await expect(page.getByLabel('G7', { exact: true })).toBeChecked();
  await expect(page.getByLabel('G7', { exact: true })).toBeEnabled();
  expect((await settings()).shot.gates.recoil).toBe(true);
  const restored = await settings();
  expect(restored.audio.max_rise_ms).toBe(3);
  expect(restored.audio.preset).toBe('standard');
  // "Learn my shot" needs 5 accepted shots of the fire mode.
  await expect(page.getByRole('button', { name: 'Learn my shot (2)' })).toBeDisabled();
});

test('FR-SHOT-009 snippet and fingerprint endpoints report missing data', async ({ request }) => {
  expect((await request.get('/api/v1/audio/snippets/999999')).status()).toBe(404);
  // FR-SHOT-005: "Save" without a teach run stores nothing.
  const train = await request.post('/api/v1/audio/fingerprint/teach/finish');
  expect(train.status()).toBe(409);
  expect((await request.delete('/api/v1/audio/fingerprint/dry')).status()).toBe(404);
  const status = await (await request.get('/api/v1/audio')).json();
  expect(status).toHaveProperty('snippets.policy');
  expect(status).toHaveProperty('fingerprints');
});

test('FR-SHOT-013 the 5 s envelope plot shows the level lines and the candidate markers', async ({
  page,
  request,
}, testInfo) => {
  // The station endpoint: the last 5 s of `audio.env.v1` in dBFS (docs/17 §4).
  const live = await request.get('/api/v1/audio/envelope?since_us=0');
  expect(live.ok()).toBe(true);
  expect(await live.json()).toMatchObject({ rate_hz: 500, window_us: 5_000_000, records: expect.any(Array) });
  const status = {
    running: true,
    config: {
      device_id: 'default',
      threshold_dbfs: -30,
      refractory_ms: 500,
      av_offset_ms: 0,
      fire_mode: 'air',
    },
    sample_rate: 48000,
    level_dbfs: -60,
    peak_hold_dbfs: -12,
    max_dbfs: -12,
    noise_floor_dbfs: -55,
    trigger_dbfs: -28,
    recent_events: [
      {
        id: 2,
        accepted: false,
        reason: 'The aim was not on the target',
        reason_code: 'not_aiming',
        level_dbfs: -14,
        onset_us: 9_000_000,
      },
      {
        id: 3,
        accepted: true,
        reason: 'Shot recorded',
        reason_code: null,
        level_dbfs: -12,
        onset_us: 8_000_000,
      },
      // Older than the 5 s window: no marker.
      {
        id: 1,
        accepted: true,
        reason: 'Shot recorded',
        reason_code: null,
        level_dbfs: -12,
        onset_us: 2_000_000,
      },
    ],
  };
  // 5 s of 500 Hz records that end at 10 s, with a click at 8 s.
  const records: [number, number][] = [];
  for (let t = 5_000_000; t <= 10_000_000; t += 2_000) {
    records.push([t, t >= 8_000_000 && t < 8_040_000 ? -12 : -58]);
  }
  let envelopeReads = 0;
  await page.route('**/api/v1/devices/audio', (route) =>
    route.fulfill({ json: [{ id: 'default', name: 'Test station microphone' }] }),
  );
  await page.route('**/api/v1/audio', (route) => route.fulfill({ json: status }));
  await page.route('**/api/v1/audio/envelope*', (route) => {
    envelopeReads += 1;
    return route.fulfill({ json: { rate_hz: 500, window_us: 5_000_000, records } });
  });
  await page.goto('/');
  await openSettings(page, 'Sound');

  const plot = page.getByRole('figure', { name: 'Envelope, last 5 s' });
  await plot.scrollIntoViewIfNeeded();
  const canvas = plot.getByTestId('audio-envelope-canvas');
  await expect(canvas).toHaveAttribute(
    'data-drawn',
    'envelope noise_floor threshold trigger peak_hold candidates',
  );
  await expect(canvas).toHaveAttribute('data-points', String(records.length));
  // One marker for each candidate onset in the window, coloured by decision.
  const markers = plot.getByTestId('audio-envelope-candidate');
  await expect(markers).toHaveCount(2);
  await expect(markers.nth(0)).toHaveClass(/accepted/);
  await expect(markers.nth(0)).toHaveAttribute('data-left', '60');
  await expect(markers.nth(1)).toHaveClass(/rejected/);
  await expect(markers.nth(1)).toHaveAttribute('data-left', '80');
  await expect(markers.nth(1)).toHaveAttribute('title', /REJECTED: Not aiming/);
  // Pixel probe: the envelope colour and the candidate colour are on the canvas.
  const counts = await canvas.evaluate((element: HTMLCanvasElement) => {
    const style = getComputedStyle(element);
    const probe = document.createElement('canvas').getContext('2d')!;
    const rgb = (name: string) => {
      probe.fillStyle = style.getPropertyValue(name).trim();
      probe.fillRect(0, 0, 1, 1);
      return Array.from(probe.getImageData(0, 0, 1, 1).data.slice(0, 3));
    };
    const pixels = element.getContext('2d')!.getImageData(0, 0, element.width, element.height).data;
    const count = (color: number[]) => {
      let total = 0;
      for (let index = 0; index < pixels.length; index += 4) {
        if (color.every((value, channel) => Math.abs(pixels[index + channel] - value) < 24)) total += 1;
      }
      return total;
    };
    // The candidate line at 80 % of the width: the rejected colour.
    const x = Math.round(element.width * 0.8);
    const column = element.getContext('2d')!.getImageData(x - 1, 0, 3, element.height).data;
    const rejected = rgb('--envelope-rejected');
    let line = 0;
    for (let index = 0; index < column.length; index += 4) {
      if (rejected.every((value, channel) => Math.abs(column[index + channel] - value) < 24)) line += 1;
    }
    return { envelope: count(rgb('--envelope-line')), line, height: element.height };
  });
  expect(counts.envelope).toBeGreaterThan(100);
  expect(counts.line).toBeGreaterThan(counts.height / 2);
  await plot.screenshot({ path: testInfo.outputPath('envelope-plot.png') });

  // Draw only while visible: another view stops the envelope reads.
  await page.getByRole('tab', { name: 'Live' }).click();
  await page.waitForTimeout(300);
  const reads = envelopeReads;
  await page.waitForTimeout(600);
  expect(envelopeReads).toBe(reads);
});
