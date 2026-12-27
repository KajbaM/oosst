/// <reference types="node" />
import { spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdirSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { networkInterfaces, tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext, type Locator, type Page } from '@playwright/test';
import { removeFolder, stopProcess } from './stationProcess';
import { openSettings } from './settingsNav';
import { startInAdvancedMode } from './uiModeState';

/**
 * E2E-11 (docs/19 §2.6): pairing over the LAN and the roles (FR-NET-001,
 * FR-NET-003, FR-NET-006, FR-SET-008, FR-UI-001).
 *
 * The test starts its own station with LAN access on, in a temporary
 * library. The owner page uses the loopback address. The coach and viewer
 * pages use the first non-loopback IPv4 address of this machine, so the
 * station sees a remote peer. The station has no test flag that treats
 * loopback as remote (design decision 14). Thus the test fails when the
 * machine has no such address.
 */
const binary = join(process.cwd(), '..', 'target', 'debug', 'oosst-station');

/**
 * The first IPv4 address of this machine that is not loopback, else null.
 * `OOSST_E2E_HIDE_LAN=1` hides all addresses. Use it only to check the
 * failure message; it cannot make the test pass.
 */
function firstLanIpv4(): string | null {
  if (process.env.OOSST_E2E_HIDE_LAN === '1') return null;
  for (const addresses of Object.values(networkInterfaces())) {
    for (const address of addresses ?? []) {
      const ipv4 = address.family === 'IPv4' || (address.family as unknown) === 4;
      if (ipv4 && !address.internal && !address.address.startsWith('127.')) return address.address;
    }
  }
  return null;
}

/** A free TCP port on all interfaces. The station binds `0.0.0.0` with LAN access on. */
async function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.once('error', reject);
    server.listen(0, '0.0.0.0', () => {
      const address = server.address();
      server.close(() =>
        typeof address === 'object' && address ? resolve(address.port) : reject(new Error('no port')),
      );
    });
  });
}

interface Station {
  port: number;
  base: string;
  stop: () => Promise<void>;
}

/**
 * Starts a station with LAN access on. The settings, the app settings and
 * the history library are temporary files. mDNS is off, so the test does
 * not advertise a station on the local network.
 */
async function startLanStation(request: APIRequestContext): Promise<Station> {
  const folder = join(tmpdir(), `oosst-e2e-lan-${randomUUID()}`);
  mkdirSync(folder, { recursive: true });
  const appSettings = join(folder, 'app.json');
  writeFileSync(
    appSettings,
    JSON.stringify({
      schema: 'oosst.settings.v1',
      settings: { network: { lan_enabled: true, mdns: false } },
    }),
  );
  const port = await freePort();
  const child = spawn(binary, ['--no-open', '--port', String(port)], {
    env: {
      ...process.env,
      OOSST_NO_TRAY: '1',
      OOSST_PORT: String(port),
      OOSST_SETTINGS_PATH: join(folder, 'settings.json'),
      OOSST_APP_SETTINGS_PATH: appSettings,
      OOSST_HISTORY_PATH: join(folder, 'oosst.db'),
    },
    stdio: 'ignore',
  });
  const base = `http://127.0.0.1:${port}`;
  const stop = async () => {
    await stopProcess(child);
    removeFolder(folder);
  };
  // The station must answer, and it must be this process.
  try {
    await expect
      .poll(
        async () => {
          if (child.exitCode !== null) return 'exited';
          return (await request.get(`${base}/api/v1/info`).catch(() => null))?.ok() ? 'ready' : 'starting';
        },
        { timeout: 30_000 },
      )
      .toBe('ready');
  } catch (error) {
    await stop();
    throw error;
  }
  return { port, base, stop };
}

async function openNetwork(page: Page, base: string): Promise<Locator> {
  // The station has a free port: the storage state of the config does not
  // reach it. The QR code address is an advanced setting (FR-UI-008).
  await startInAdvancedMode(page);
  await page.goto(`${base}/`);
  await openSettings(page, 'Station');
  const section = page.getByRole('region', { name: 'Network' });
  await section.scrollIntoViewIfNeeded();
  await expect(section.getByRole('heading', { name: 'Network' })).toBeVisible();
  return section;
}

/** Presses Add device for the role and returns the PIN that the owner page shows. */
async function addDevice(section: Locator, role: 'coach' | 'viewer'): Promise<string> {
  await section.getByRole('combobox', { name: 'Role of the new device' }).selectOption(role);
  await section.getByRole('button', { name: 'Add device' }).click();
  const panel = section.getByRole('group', { name: 'Pairing' });
  await expect(panel).toContainText(role);
  const pin = panel.getByLabel('PIN', { exact: true });
  await expect(pin).toHaveText(/^\d{6}$/);
  return (await pin.textContent()) ?? '';
}

/**
 * The coach and viewer pages share one address, and the station accepts
 * one pairing attempt per second from one address (FR-NET-003). This
 * value is the time of the last attempt.
 */
let lastAttempt = 0;

/** Enters the PIN on the `/pair` page, then opens the station UI. */
async function pairWithPin(page: Page, pin: string, name: string, role: 'coach' | 'viewer') {
  await page.getByRole('textbox', { name: 'PIN' }).fill(pin);
  await page.getByRole('textbox', { name: 'Device name' }).fill(name);
  const wait = lastAttempt + 1_100 - Date.now();
  if (wait > 0) await page.waitForTimeout(wait);
  lastAttempt = Date.now();
  await page.getByRole('button', { name: 'Pair' }).click();
  await expect(page.getByRole('status')).toHaveText(`This device is paired as ${role}.`);
  await page.getByRole('link', { name: 'Open the station' }).click();
  await expect(page.getByLabel('Role', { exact: true })).toHaveText(role.toUpperCase());
}

/** Sends `POST /api/v1/session/action` from the page with its client token. */
async function sessionAction(page: Page, name: string, args: object = {}) {
  return page.evaluate(
    async ({ name, args }) => {
      const token = window.localStorage.getItem('oosst.v1.client_token');
      const response = await fetch('/api/v1/session/action', {
        method: 'POST',
        headers: { 'content-type': 'application/json', authorization: `Bearer ${token}` },
        body: JSON.stringify({ name, args }),
      });
      return { status: response.status, body: (await response.json()) as unknown };
    },
    { name, args },
  );
}

/** Sends a WebSocket `cmd` from the page with its client token and returns the `ack` data. */
async function streamCommand(page: Page, name: string) {
  return page.evaluate(async (name) => {
    const token = window.localStorage.getItem('oosst.v1.client_token');
    const socket = new WebSocket(`ws://${window.location.host}/api/v1/ws`);
    try {
      return await new Promise<unknown>((resolve, reject) => {
        const timer = setTimeout(() => reject(new Error('no ack in 10 s')), 10_000);
        socket.onerror = () => reject(new Error('socket error'));
        socket.onopen = () =>
          socket.send(
            JSON.stringify({
              type: 'hello',
              data: {
                protocol: 'oosst.v1',
                client_id: window.localStorage.getItem('oosst.v1.client_id'),
                client_name: 'E2E-11 command check',
                token,
                want: [],
              },
            }),
          );
        socket.onmessage = (event) => {
          if (typeof event.data !== 'string') return;
          const message = JSON.parse(event.data) as { type: string; id?: string; data: unknown };
          if (message.type === 'welcome')
            socket.send(JSON.stringify({ type: 'cmd', id: 'e2e-11', data: { name, args: {} } }));
          if (message.type === 'ack' && message.id === 'e2e-11') {
            clearTimeout(timer);
            resolve(message.data);
          }
        };
      });
    } finally {
      socket.close();
    }
  }, name);
}

test('E2E-11 pair a coach with a PIN; a viewer cannot run commands', async ({ page, browser, request }) => {
  test.setTimeout(120_000);
  const lanIp = firstLanIpv4();
  if (!lanIp)
    throw new Error(
      'E2E-11 needs a non-loopback IPv4 address on this machine, and it found none. ' +
        'The remote pages must reach the station from a non-loopback address, because ' +
        'a loopback client is always the owner. Connect a network interface and run the test again.',
    );
  const station = await startLanStation(request);
  const coach = await browser.newContext();
  const viewer = await browser.newContext();
  try {
    const remote = `http://${lanIp}:${station.port}`;
    const session = async () =>
      (await (await request.get(`${station.base}/api/v1/session`)).json()) as {
        session_id: string;
        status: string;
      };

    // The owner opens the loopback address and sees the LAN address.
    await page.setViewportSize({ width: 1440, height: 1000 });
    const section = await openNetwork(page, station.base);
    await expect(section.getByRole('checkbox', { name: 'LAN access' })).toBeChecked();
    await expect(section.getByRole('link', { name: `${remote}/` })).toBeVisible();
    const created = await request.post(`${station.base}/api/v1/session`, {
      data: { title: 'E2E-11 session', target_id: 'issf_10m_air_pistol', input_mode: 'simulator' },
    });
    expect(created.ok()).toBe(true);
    const sessionId = ((await created.json()) as { session_id: string }).session_id;
    expect((await session()).status).toBe('running');

    // A remote browser without a token goes to the pairing page.
    const coachPage = await coach.newPage();
    await startInAdvancedMode(coachPage);
    await coachPage.goto(`${remote}/`);
    await expect(coachPage).toHaveURL(`${remote}/pair?reason=unauthorized`);
    await expect(coachPage.getByText('This device is not paired with the station.')).toBeVisible();

    // The owner adds a coach, and the coach pairs with the PIN.
    const coachPin = await addDevice(section, 'coach');
    await pairWithPin(coachPage, coachPin, 'E2E-11 coach', 'coach');
    await expect(section.getByRole('group', { name: 'Pairing' })).toHaveCount(0);
    await expect(section.getByRole('row', { name: /E2E-11 coach/ })).toContainText('coach');
    const coachToken = await coachPage.evaluate(() => window.localStorage.getItem('oosst.v1.client_token'));
    expect(coachToken).toBeTruthy();

    // The coach runs session commands.
    await coachPage.getByRole('button', { name: 'Pause session' }).click();
    await expect.poll(async () => (await session()).status).toBe('paused');
    await coachPage.getByRole('button', { name: 'Resume' }).click();
    await expect.poll(async () => (await session()).status).toBe('running');
    // A discard is an owner command (docs/17 §3.7).
    expect(
      await sessionAction(coachPage, 'session.discard', { session_id: sessionId, confirm: true }),
    ).toMatchObject({ status: 403, body: { error: { code: 'not_allowed' } } });
    expect((await session()).status).toBe('running');

    // A coach gets no field that only the owner can change (docs/17 §2).
    await openSettings(coachPage, 'Station');
    const lane = coachPage.getByRole('form', { name: 'Lane and coaching' });
    await expect(lane.getByRole('spinbutton', { name: 'Camera preview JPEG quality' })).toBeVisible();
    await expect(lane.getByRole('spinbutton', { name: 'Lane number' })).toHaveCount(0);
    await expect(coachPage.getByRole('form', { name: 'Data storage' })).toHaveCount(0);
    await coachPage.getByRole('tab', { name: 'Live', exact: true }).click();

    // The owner adds a viewer, and the viewer pairs with the PIN.
    const viewerPin = await addDevice(section, 'viewer');
    const viewerPage = await viewer.newPage();
    await viewerPage.goto(`${remote}/pair`);
    await pairWithPin(viewerPage, viewerPin, 'E2E-11 viewer', 'viewer');
    await expect(section.getByRole('row', { name: /E2E-11 viewer/ })).toContainText('viewer');

    // The viewer sees the session, but no controls.
    await expect(viewerPage.getByRole('heading', { name: 'E2E-11 session', exact: true })).toBeVisible();
    for (const control of ['Pause session', 'End session', 'Simulate shot']) {
      await expect(viewerPage.getByRole('button', { name: control })).toHaveCount(0);
    }
    await expect(viewerPage.getByRole('tab', { name: 'Settings' })).toHaveCount(0);
    // The station refuses each command of the viewer, on REST and on the stream.
    expect(await sessionAction(viewerPage, 'session.pause')).toMatchObject({
      status: 403,
      body: { error: { code: 'not_allowed' } },
    });
    expect(await streamCommand(viewerPage, 'session.pause')).toMatchObject({
      ok: false,
      error: { code: 'not_allowed' },
    });
    expect((await session()).status).toBe('running');

    // The coach ends the session. The summary has no discard for a coach.
    await coachPage.getByRole('button', { name: 'End session' }).click();
    const summary = coachPage.getByRole('dialog', { name: 'End of session summary' });
    await expect(summary).toBeVisible();
    await expect(summary.getByRole('button', { name: 'Discard session' })).toHaveCount(0);
    await expect.poll(async () => (await session()).status).toBe('ended');

    // The owner revokes the coach. The coach page goes to the pairing page.
    await section.getByRole('button', { name: 'Revoke E2E-11 coach' }).click();
    await expect(section.getByRole('row', { name: /E2E-11 coach/ })).toHaveCount(0);
    await expect(coachPage).toHaveURL(`${remote}/pair?reason=revoked`);
    await expect(coachPage.getByText('The owner revoked the access of this device.')).toBeVisible();
    const refused = await request.get(`${remote}/api/v1/session`, {
      headers: { authorization: `Bearer ${coachToken}` },
    });
    expect(refused.status()).toBe(401);
    // The viewer keeps its access.
    await expect(viewerPage.getByLabel('Role', { exact: true })).toHaveText('VIEWER');
  } finally {
    await coach.close();
    await viewer.close();
    await station.stop();
  }
});

interface NetworkAddresses {
  urls: string[];
  addresses: { url: string; host: string; interface: string | null; kind: string }[];
  qr_url: string | null;
  qr_host: string | null;
  qr_host_available: boolean;
}

test('FR-SET-008 QR code address selection changes the URL QR code and the pairing QR code', async ({
  page,
  request,
}) => {
  test.setTimeout(60_000);
  const station = await startLanStation(request);
  try {
    const network = async () =>
      (await (await request.get(`${station.base}/api/v1/network`)).json()) as NetworkAddresses;
    const first = await network();
    expect(first.addresses.length).toBeGreaterThan(0);
    expect(first.addresses.map((address) => address.url)).toEqual(first.urls);
    expect(first.qr_url).toBe(first.urls[0]);
    expect(first.qr_host).toBeNull();
    // A virtual interface never comes before a LAN address (FR-NET-003).
    const kinds = first.addresses.map((address) => address.kind);
    const lastLan = Math.max(kinds.lastIndexOf('default_route'), kinds.lastIndexOf('lan'));
    const firstVirtual = kinds.indexOf('virtual');
    if (firstVirtual >= 0) expect(firstVirtual).toBeGreaterThan(lastLan);

    await page.setViewportSize({ width: 1440, height: 1000 });
    const section = await openNetwork(page, station.base);
    const selection = section.getByRole('combobox', { name: 'QR code address' });
    await expect(selection).toHaveValue('');
    await expect(selection.locator('option').first()).toHaveText(`Automatic (${first.urls[0]})`);
    await expect(section.getByRole('img', { name: `QR code of ${first.urls[0]}` })).toBeVisible();

    // Select the last address: on a machine with two addresses it is not the default.
    const chosen = first.addresses[first.addresses.length - 1];
    await selection.selectOption(chosen.host);
    await expect(section.getByRole('img', { name: `QR code of ${chosen.url}` })).toBeVisible();
    // Wait for the stored setting. With one address, `qr_url` has this value
    // also before the station stores the selection.
    await expect.poll(async () => (await network()).qr_host).toBe(chosen.host);
    expect((await network()).qr_url).toBe(chosen.url);

    // The pairing QR code uses the same address.
    await section.getByRole('button', { name: 'Add device' }).click();
    const panel = section.getByRole('group', { name: 'Pairing' });
    await expect(panel).toContainText(`open ${chosen.url}pair on the device and enter the PIN`);
    await panel.getByRole('button', { name: 'Cancel pairing' }).click();
    await expect(panel).toBeHidden();
    // The station has no open pairing any more (FR-NET-014).
    const again = await request.delete(`${station.base}/api/v1/pairing`);
    expect(await again.json()).toEqual({ ended: false });

    // Automatic resets the setting.
    await selection.selectOption('');
    await expect.poll(async () => (await network()).qr_host).toBeNull();
    await expect(section.getByRole('img', { name: `QR code of ${first.urls[0]}` })).toBeVisible();
  } finally {
    await station.stop();
  }
});
