import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

/**
 * FR-EXT-006 (docs/18 §7): Settings → Devices shows each input of the
 * station as the same device card. A future sensor kind uses the same card
 * with its battery and signal. The source list is mocked, so the test does
 * not depend on the devices of the machine.
 */

const sources = [
  {
    kind: 'camera',
    devices: [
      { id: 'cam-1', name: 'Range camera', transport: 'v4l2', available: true, capabilities: ['aim.v1'] },
    ],
    devices_error: null,
    status: { connected: true, battery_pct: null, signal_pct: null, errors: [] },
    controls: [
      { device_id: 'cam-1', key: '9963776', name: 'Brightness', current: 128 },
      { device_id: 'cam-1', key: '10094850', name: 'Exposure', current: 150 },
    ],
    controls_error: null,
    streams: [{ device_id: 'cam-1', kind: { id: 'aim.v1' }, rate_hz: 100 }],
  },
  {
    kind: 'audio',
    devices: [
      { id: 'mic:USB', name: 'USB microphone', transport: 'audio', available: false, capabilities: [] },
    ],
    devices_error: null,
    status: { connected: false, battery_pct: null, signal_pct: null, errors: ['The microphone is lost.'] },
    controls: [],
    controls_error: null,
    streams: [],
  },
  {
    kind: 'heart_rate',
    devices: [
      { id: 'hr-1', name: 'Chest strap', transport: 'ble', available: true, capabilities: ['hr.v1'] },
    ],
    devices_error: null,
    status: { connected: true, battery_pct: 81.6, signal_pct: 64, errors: [] },
    controls: [],
    controls_error: null,
    streams: [{ device_id: 'hr-1', kind: { id: 'hr.v1' }, rate_hz: null }],
  },
];

test('FR-EXT-006 every source shows as the same device card', async ({ page }) => {
  await page.route('**/api/v1/devices/sources', (route) => route.fulfill({ json: sources }));
  await page.goto('/');
  await openSettings(page, 'Camera');
  const section = page.getByRole('region', { name: 'Devices' });
  await expect(section.locator('[data-source-kind]')).toHaveCount(3);

  const camera = section.getByRole('article', { name: 'Camera' });
  await expect(camera.locator('.device-state')).toHaveText('Connected');
  await expect(camera.getByRole('list', { name: 'Devices' })).toHaveText('Range camera available (V4L2)');
  await expect(camera.getByRole('list', { name: 'Streams' })).toHaveText('aim.v1 at 100 Hz');
  await expect(camera).toContainText('2 controls');

  const microphone = section.getByRole('article', { name: 'Microphone' });
  await expect(microphone.locator('.device-state')).toHaveText('Not connected');
  await expect(microphone.getByRole('alert')).toHaveText('The microphone is lost.');
  await expect(microphone.locator('[data-device-id="mic:USB"]')).toHaveAttribute('data-available', 'false');

  const sensor = section.getByRole('article', { name: 'heart_rate' });
  await expect(sensor).toContainText('Battery 82 % Signal 64 %');
  await expect(sensor.getByRole('list', { name: 'Streams' })).toHaveText('hr.v1, irregular');
});

test('FR-EXT-006 a device card shows the same message only one time', async ({ page }) => {
  const message = 'Camera cam-1 is not connected';
  const lost = {
    ...sources[0],
    status: { connected: false, battery_pct: null, signal_pct: null, errors: [message] },
    controls: [],
    controls_error: message,
  };
  await page.route('**/api/v1/devices/sources', (route) => route.fulfill({ json: [lost] }));
  await page.goto('/');
  await openSettings(page, 'Camera');
  const card = page.getByRole('article', { name: 'Camera' });
  await expect(card.getByRole('alert')).toHaveText([message]);
});
