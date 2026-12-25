/// <reference types="node" />
import { randomUUID } from 'node:crypto';
import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { openSettings } from './settingsNav';

/**
 * Settings → Network and the pairing events (FR-SET-008, FR-NET-003,
 * FR-NET-006, FR-UI-004). The shared station is local only and the test
 * browser is on loopback, so the page is an owner page. One pairing is open
 * at a time on the station, and the station accepts one pairing attempt per
 * second from one address. Thus the tests of this file run one after the
 * other, and no other spec file starts a pairing on the shared station.
 */
test.describe.configure({ mode: 'serial' });

interface Started {
  pin: string;
  qr_svg: string;
  qr_payload: string;
}

async function start(request: APIRequestContext, role: 'coach' | 'viewer'): Promise<Started> {
  const response = await request.post('/api/v1/pairing/start', { data: { role } });
  expect(response.ok()).toBe(true);
  return (await response.json()) as Started;
}

/** `POST /api/v1/pairing/complete`; waits and tries again after a 429. */
async function complete(request: APIRequestContext, body: object) {
  for (let attempt = 0; ; attempt += 1) {
    const response = await request.post('/api/v1/pairing/complete', { data: body });
    if (response.status() !== 429 || attempt === 5) return response;
    await new Promise((resolve) => setTimeout(resolve, 1100));
  }
}

/** Pairs a client through the API and returns its id. */
async function pair(request: APIRequestContext, role: 'coach' | 'viewer', name: string): Promise<string> {
  const { pin } = await start(request, role);
  const clientId = `e2e-${randomUUID().slice(0, 8)}`;
  const response = await complete(request, { pin, client_id: clientId, client_name: name });
  expect(response.ok()).toBe(true);
  return clientId;
}

async function openNetwork(page: Page) {
  await page.goto('/');
  await openSettings(page, 'Station');
  const section = page.getByRole('region', { name: 'Network' });
  await section.scrollIntoViewIfNeeded();
  await expect(section.getByRole('heading', { name: 'Network' })).toBeVisible();
  return section;
}

// A test can end while a route handler still waits for `route.fetch()`.
// Playwright reports that as an error outside of the tests.
test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});

test('FR-SET-008 network page shows LAN, URLs, QR and clients', async ({ page, request }) => {
  const name = `E2E tablet ${randomUUID().slice(0, 6)}`;
  const clientId = await pair(request, 'coach', name);
  try {
    let section = await openNetwork(page);
    const lan = section.getByRole('checkbox', { name: 'LAN access' });
    await expect(lan).not.toBeChecked();
    await expect(section.getByRole('checkbox', { name: 'mDNS advertisement' })).toBeChecked();
    await expect(section).toContainText('LAN access is off');
    // The station stores the toggle and binds the value at the next start.
    const notice = section.getByRole('status', { name: 'Restart notice' });
    await expect(notice).toHaveCount(0);
    await lan.check();
    await expect(notice).toContainText('after a restart of the station');
    await lan.uncheck();
    await expect(notice).toHaveCount(0);

    const row = section.getByRole('row', { name: new RegExp(name) });
    await expect(row).toContainText('coach');
    await expect(row.locator('[data-column="last-seen"]')).not.toHaveText('');
    // No open socket: no latency.
    await expect(row.locator('[data-column="latency"]')).toHaveText('—');

    // A station with LAN access on: the URLs and a QR code of the first URL.
    const { qr_svg } = await start(request, 'viewer');
    const lanUrl = 'http://192.0.2.10:18080/';
    await page.route('**/api/v1/network', async (route) => {
      const real = (await (await route.fetch()).json()) as Record<string, unknown>;
      await route.fulfill({
        json: { ...real, lan_enabled: true, mdns: true, urls: [lanUrl, 'http://oosst.local:18080/'], qr_svg },
      });
    });
    section = await openNetwork(page);
    await expect(section.getByRole('link', { name: lanUrl })).toHaveAttribute('href', lanUrl);
    await expect(section.getByRole('link', { name: 'http://oosst.local:18080/' })).toBeVisible();
    await expect(section.getByRole('img', { name: `QR code of ${lanUrl}` })).toBeVisible();
    await expect(section).not.toContainText('LAN access is off');

    await section
      .getByRole('row', { name: new RegExp(name) })
      .getByRole('button', { name: `Revoke ${name}` })
      .click();
    await expect(section.getByRole('row', { name: new RegExp(name) })).toHaveCount(0);
    const listed = (await (await request.get('/api/v1/pairing/clients')).json()) as {
      clients: { client_id: string }[];
    };
    expect(listed.clients.map((client) => client.client_id)).not.toContain(clientId);
  } finally {
    await request.patch('/api/v1/settings/app', { data: { network: { lan_enabled: false } } });
    await request.delete(`/api/v1/pairing/clients/${clientId}`);
  }
});

test('FR-SET-008 add device shows PIN, QR and the remaining time', async ({ page, request }) => {
  const section = await openNetwork(page);
  await section.getByRole('combobox', { name: 'Role of the new device' }).selectOption('viewer');
  await section.getByRole('button', { name: 'Add device' }).click();
  const panel = section.getByRole('group', { name: 'Pairing' });
  const pin = panel.getByLabel('PIN', { exact: true });
  await expect(pin).toHaveText(/^\d{6}$/);
  await expect(panel.getByRole('img', { name: 'QR code for pairing' })).toBeVisible();
  await expect(panel).toContainText('viewer');
  const left = panel.getByLabel('Time left', { exact: true });
  await expect(left).toHaveText(/^[0-5]:\d\d$/);
  const first = await left.textContent();
  await expect(left).not.toHaveText(first ?? '', { timeout: 3000 });

  // A client pairs with the PIN: the panel closes and the client is listed.
  const name = `E2E phone ${randomUUID().slice(0, 6)}`;
  const clientId = `e2e-${randomUUID().slice(0, 8)}`;
  try {
    const response = await complete(request, {
      pin: (await pin.textContent()) ?? '',
      client_id: clientId,
      client_name: name,
    });
    expect(response.ok()).toBe(true);
    await expect(panel).toHaveCount(0);
    await expect(section.getByRole('row', { name: new RegExp(name) })).toContainText('viewer');
  } finally {
    await request.delete(`/api/v1/pairing/clients/${clientId}`);
  }
});

test('FR-UI-004 owner sees pairing toasts', async ({ page, request }) => {
  test.setTimeout(60_000);
  await page.goto('/');
  await expect(page.getByLabel('Role', { exact: true })).toHaveText('OWNER');
  const toast = (text: RegExp) => page.getByRole('status', { name: 'Pairing' }).filter({ hasText: text });

  const name = `E2E toast ${randomUUID().slice(0, 6)}`;
  const clientId = await pair(request, 'coach', name);
  try {
    await expect(toast(new RegExp(`${name} is paired as coach`))).toBeVisible();
    expect((await request.delete(`/api/v1/pairing/clients/${clientId}`)).ok()).toBe(true);
    await expect(toast(new RegExp(`Access of ${name} is revoked`))).toBeVisible();
  } finally {
    await request.delete(`/api/v1/pairing/clients/${clientId}`);
  }

  // Five wrong PINs end the pairing (FR-NET-003).
  const { pin } = await start(request, 'viewer');
  const wrong = pin === '000000' ? '111111' : '000000';
  for (let attempt = 0; attempt < 5; attempt += 1) {
    const response = await complete(request, {
      pin: wrong,
      client_id: 'e2e-wrong',
      client_name: 'E2E wrong',
    });
    expect(response.status()).toBe(401);
    await new Promise((resolve) => setTimeout(resolve, 1050));
  }
  await expect(toast(/Pairing ended after 5 wrong attempts/)).toBeVisible();
});
