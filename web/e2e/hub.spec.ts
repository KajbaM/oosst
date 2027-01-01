/// <reference types="node" />
import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext } from '@playwright/test';
import { controlFindings, noHorizontalScroll, smallTargets } from './layoutChecks';
import { removeFolder, stopProcess } from './stationProcess';

/**
 * The hub grid (FR-HUB-004, `multi-station-hub` task 3.1) with 4 simulated
 * stations and 1 hub on loopback. The hub pairs with lanes 1 to 3 by the
 * REST route, and the user pairs lane 4 in the grid with its PIN
 * (FR-HUB-003). Each tile shows the live target, the session phase, the
 * round-trip time and, after a shot, the last score. A stopped station
 * shows "Connection lost" with the time of the last data. mDNS is off in
 * each process, so the test does not advertise on the local network.
 */
// The results "Of one day" have the sessions of the local day. At midnight the
// sessions of this test are in two days, so the browser has a time zone in which
// the time is between 12:00 and 13:00. The sign of an `Etc` zone is inverse.
const hoursToNoon = 12 - new Date().getUTCHours();
test.use({
  timezoneId: hoursToNoon === 0 ? 'Etc/GMT' : `Etc/GMT${hoursToNoon > 0 ? '-' : '+'}${Math.abs(hoursToNoon)}`,
});

const binary = join(process.cwd(), '..', 'target', 'debug', 'oosst-station');
const baseScenario = join(process.cwd(), '..', 'testdata', 'scenarios', 'basic_ap10.json');

/**
 * The scenario of the 4 lane stations: `basic_ap10` at 30 fps with a frame
 * loop (FR-SIM-001). Four debug stations that render 100 fps each overload
 * a CI runner with 4 vCPUs: the frames come late and no shot is detected.
 */
function laneScenario(): string {
  const scenario = JSON.parse(readFileSync(baseScenario, 'utf8')) as Record<string, unknown>;
  const path = join(tmpdir(), `oosst-e2e-hub-scenario-${randomUUID()}.json`);
  writeFileSync(path, JSON.stringify({ ...scenario, fps: 30, camera: { frame_loop: 30 } }));
  return path;
}

async function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = createServer();
    server.once('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      server.close(() =>
        typeof address === 'object' && address ? resolve(address.port) : reject(new Error('no port')),
      );
    });
  });
}

interface Process {
  child: ChildProcess;
  base: string;
  folder: string;
}

/** Starts a station (`--simulate`) or the hub (`--hub`) with temporary files. */
async function startProcess(
  request: APIRequestContext,
  args: string[],
  settings: Record<string, unknown>,
): Promise<Process> {
  const folder = join(tmpdir(), `oosst-e2e-hub-${randomUUID()}`);
  mkdirSync(folder, { recursive: true });
  const appSettings = join(folder, 'app.json');
  writeFileSync(appSettings, JSON.stringify({ schema: 'oosst.settings.v1', settings }));
  const port = await freePort();
  const child = spawn(binary, ['--no-open', '--port', String(port), ...args], {
    env: {
      ...process.env,
      OOSST_NO_TRAY: '1',
      OOSST_PORT: String(port),
      OOSST_SETTINGS_PATH: join(folder, 'settings.json'),
      OOSST_APP_SETTINGS_PATH: appSettings,
      OOSST_HISTORY_PATH: join(folder, 'oosst.db'),
      // The hub keeps its station list and tokens in the data folder.
      XDG_DATA_HOME: folder,
      LOCALAPPDATA: folder,
    },
    stdio: 'ignore',
  });
  const started: Process = { child, base: `http://127.0.0.1:${port}`, folder };
  await expect
    .poll(
      async () => {
        if (child.exitCode !== null) return 'exited';
        return (await request.get(`${started.base}/api/v1/info`).catch(() => null))?.ok()
          ? 'ready'
          : 'starting';
      },
      { timeout: 30_000 },
    )
    .toBe('ready');
  return started;
}

async function stop(started: Process): Promise<void> {
  await stopProcess(started.child);
  removeFolder(started.folder);
}

/** The PIN of a coach pairing that the owner of `station` starts. */
async function pin(request: APIRequestContext, station: Process): Promise<string> {
  const response = await request.post(`${station.base}/api/v1/pairing/start`, { data: { role: 'coach' } });
  expect(response.ok(), await response.text()).toBe(true);
  const body = (await response.json()) as { pin: string };
  return body.pin;
}

test.describe.configure({ mode: 'serial' });

test('FR-HUB-004 FR-HUB-003 FR-HUB-005 FR-HUB-006 FR-HUB-007 FR-HUB-008 FR-HUB-009 FR-HUB-024 hub grid of 4 lanes: live target, phase, round trip, pairing, results board, range commands, start list, ranking, collection, camera lost and connection lost', async ({
  page,
  request,
}) => {
  test.setTimeout(150_000);
  const processes: Process[] = [];
  try {
    const scenario = laneScenario();
    const stations: Process[] = [];
    for (let lane = 1; lane <= 4; lane += 1) {
      const station = await startProcess(request, ['--simulate', scenario], {
        network: { mdns: false },
        station: { lane_number: lane, lane_name: `Range ${lane}` },
      });
      processes.push(station);
      stations.push(station);
      const session = await request.post(`${station.base}/api/v1/session`, {
        data: { title: `Lane ${lane}`, target_id: 'issf_10m_air_pistol', input_mode: 'camera' },
      });
      expect(session.ok(), await session.text()).toBe(true);
    }
    const hub = await startProcess(request, ['--hub'], { network: { mdns: false } });
    processes.push(hub);
    const ids: string[] = [];
    for (const [index, station] of stations.entries()) {
      const added = await request.post(`${hub.base}/api/v1/hub/stations`, {
        data: { url: `${station.base}/` },
      });
      expect(added.ok(), await added.text()).toBe(true);
      const entry = (await added.json()) as { station_id: string };
      ids.push(entry.station_id);
      if (index < 3) {
        const paired = await request.post(`${hub.base}/api/v1/hub/stations/${entry.station_id}/pair`, {
          data: { pin: await pin(request, station) },
        });
        expect(paired.ok(), await paired.text()).toBe(true);
      }
    }

    await page.goto(`${hub.base}/`);
    await expect(page.getByRole('heading', { name: 'Range hub' })).toBeVisible();
    const tiles = page.getByRole('region', { name: 'Lanes' }).getByRole('article');
    await expect(tiles).toHaveCount(4);
    const tile = (lane: number) => page.getByRole('article', { name: `Lane ${lane}: Range ${lane}` });
    for (const lane of [1, 2, 3]) {
      await expect(tile(lane).getByRole('status')).toHaveText('Connected', { timeout: 20_000 });
      await expect(tile(lane).getByLabel(`Live target of Range ${lane}`)).toBeVisible();
      // The phase is the label of the session timer.
      await expect(tile(lane).locator('dd').nth(1)).toHaveText('Training');
      await expect(tile(lane).locator('dd').nth(3)).toHaveText(/^\d+ ms$/, { timeout: 10_000 });
    }

    // The name of a lane opens the UI of its station (FR-HUB-015).
    const opened = page.waitForEvent('popup');
    await tile(1).getByRole('link', { name: 'Range 1' }).click();
    const lanePage = await opened;
    await expect(lanePage).toHaveURL(new RegExp(`^${stations[0].base}/`));
    await expect(lanePage.getByTestId('timer-phase')).toHaveText('Training');
    await lanePage.close();

    // Lane 4: the user types the PIN of the station in the grid.
    await expect(tile(4).getByRole('status')).toHaveText('Not paired');
    await tile(4)
      .getByLabel('PIN of Range 4')
      .fill(await pin(request, stations[3]));
    await tile(4).getByRole('button', { name: 'Pair' }).click();
    await expect(tile(4).getByRole('status')).toHaveText('Connected', { timeout: 20_000 });

    // A shot of the simulated shooter gives a score on its tile. The test
    // waits for each lane, because the results of the day need 4 scores.
    const scores = tiles.locator('.hub-score').filter({ hasText: /^\d+\.\d$/ });
    await expect(scores).toHaveCount(4, { timeout: 60_000 });

    // The results board (FR-HUB-006): one row for each paired lane, and the
    // total of a lane with a shot within 1 s of its tile.
    const board = page.getByRole('region', { name: 'Results' });
    await expect(board.locator('tbody tr')).toHaveCount(4);
    await expect(
      board
        .locator('.hub-board-total')
        .filter({ hasText: /^\d+\.\d \/ \d+$/ })
        .first(),
    ).toBeVisible({
      timeout: 1_500,
    });
    // The board follows the switch Decimal | Integer of the toolbar (FR-SCO-010).
    const scoreMode = page.getByRole('group', { name: 'Score display' });
    await scoreMode.getByRole('button', { name: 'Integer scores' }).click();
    await expect(
      board
        .locator('.hub-board-total')
        .filter({ hasText: /^\d+ \/ \d+\.\d$/ })
        .first(),
    ).toBeVisible();
    await scoreMode.getByRole('button', { name: 'Decimal scores' }).click();
    await expect(board.locator('tbody tr').first().locator('td').nth(0)).toHaveText('–');

    // The tile of a lane tells that its camera gives no data (FR-HUB-024).
    const injected = await request.post(`${stations[2].base}/api/v1/simulator/events`, {
      data: { type: 'camera_disconnect', t_s: 0.2, duration_s: 4 },
    });
    expect(injected.ok(), await injected.text()).toBe(true);
    const cameraLost = tiles.getByRole('alert').filter({ hasText: 'Camera lost.' });
    await expect(cameraLost).toHaveCount(1, { timeout: 10_000 });
    await expect(tile(3).getByRole('alert')).toHaveText(/^Camera lost\./);
    await expect(cameraLost).toHaveCount(0, { timeout: 30_000 });

    // Range commands (FR-HUB-005): end the sessions, a new match and a
    // synchronised start on the 4 lanes.
    const range = page.getByRole('region', { name: 'Range commands' });
    const result = range.getByRole('status');
    await range.getByRole('button', { name: 'Select all' }).click();
    await expect(range.getByText('4 of 4 lanes selected')).toBeVisible();
    await range.getByRole('button', { name: 'End', exact: true }).click();
    await range.getByRole('button', { name: 'End the selected lanes (4)' }).click();
    await expect(result).toHaveText(/^End: applied on 4 of 4 lanes, within \d+ ms\.$/);
    await range
      .getByLabel('Preset of a new session')
      .selectOption({ label: 'ISSF 10 m Air Pistol – Qualification' });
    // The start list (FR-HUB-008): a name for lanes 1 and 2.
    // A pasted list fills the lanes (FR-HUB-017), and the user corrects a name.
    await range.getByLabel('Shooter on lane 1: Range 1').evaluate((field) => {
      const clipboardData = new DataTransfer();
      clipboardData.setData('text', 'Ana\r\nBro\r\n');
      field.dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }));
    });
    await expect(range.getByLabel('Shooter on lane 2: Range 2')).toHaveValue('Bro');
    await range.getByLabel('Shooter on lane 2: Range 2').fill('Bor');
    await range.getByRole('button', { name: 'New session', exact: true }).click();
    await expect(result).toHaveText(/^New session: applied on 4 of 4 lanes, within \d+ ms\.$/);
    await range.getByRole('button', { name: 'Start', exact: true }).click();
    await expect(result).toHaveText(/^Start: applied on 4 of 4 lanes, within \d+ ms\.$/);
    // The setup of a new session closes during the relay (FR-HUB-020).
    const setup = range.getByLabel('Preset of a new session');
    await expect(setup).toBeHidden();
    for (const lane of [1, 2, 3, 4]) {
      await expect(tile(lane).locator('dd').nth(1)).toHaveText('Preparation & sighting', { timeout: 10_000 });
      // The time left of the phase counts down (FR-HUB-013).
      const left = tile(lane).locator('.hub-time');
      await expect(left).toHaveText(/^\d\d:\d\d$/);
      const before = await left.textContent();
      await expect(left).not.toHaveText(before ?? '', { timeout: 3_000 });
      // The next shot is a sighter: the tile shows the triangle (FR-LIVE-010).
      await expect(tile(lane).getByLabel(`Live target of Range ${lane}, sighters`)).toBeVisible();
    }
    const firstRow = board.locator('tbody tr').first();
    await expect(board.locator('tbody tr').locator('td:nth-child(2)')).toHaveText(['Ana', 'Bor', '–', '–']);
    await range.getByText('Set up a new session').click();
    await expect(setup).toBeVisible();
    await expect(range.getByLabel('Shooter on lane 1: Range 1')).toHaveValue('Ana');
    await range.getByText('Set up a new session').click();
    await expect(setup).toBeHidden();
    // Each tile has the name of its shooter (FR-HUB-014).
    await expect(tiles.locator('.hub-shooter')).toHaveText(['Ana', 'Bor', 'No shooter', 'No shooter']);
    await expect(firstRow.locator('td').nth(1)).toHaveText('ISSF 10 m Air Pistol – Qualification');
    // The ranking (FR-HUB-009): one group for the match, the lanes with a
    // name in it, and no place before the first match shot of a lane.
    await page.getByRole('button', { name: 'Results', exact: true }).click();
    const ranking = page.getByRole('region', { name: 'Ranking' });
    // The list form waits: the rows follow the tiles up to 0.5 s later.
    await expect(ranking.locator('caption')).toHaveText(['ISSF 10 m Air Pistol – Qualification']);
    await expect(ranking.locator('tbody tr')).toHaveCount(4);
    await expect(ranking.getByRole('rowheader', { name: 'Ana' })).toBeVisible();
    await expect(range).toBeHidden();
    // Large text: a screen on the wall shows it.
    const size = (part: string) =>
      ranking
        .locator(part)
        .first()
        .evaluate((element) => parseFloat(getComputedStyle(element).fontSize));
    expect(await size('tbody th')).toBeGreaterThanOrEqual(24);
    expect(await size('.hub-ranking-total')).toBeGreaterThanOrEqual(24);
    // The wall display (FR-HUB-016): no controls, and the pages turn when
    // the list is longer than the screen. The height is clearly less than the
    // list with each font.
    const size0 = page.viewportSize() ?? { width: 1280, height: 720 };
    await page.setViewportSize({ width: 1280, height: 260 });
    await page.getByRole('button', { name: 'Wall display' }).click();
    const wall = page.getByRole('dialog', { name: 'Wall display' });
    await expect(wall.locator('tbody tr')).toHaveCount(4);
    const area = wall.locator('.hub-wall-area');
    await expect.poll(() => area.evaluate((box) => box.scrollTop), { timeout: 15_000 }).toBeGreaterThan(50);
    await page.keyboard.press('Escape');
    await expect(wall).toBeHidden();
    await page.setViewportSize(size0);
    await page.getByRole('button', { name: 'Lanes', exact: true }).click();
    // A second start: each lane refuses, and each tile shows the reason of its station.
    await range.getByRole('button', { name: 'Start', exact: true }).click();
    await expect(result).toHaveText('Start: applied on 0 of 4 lanes.');
    for (const lane of [1, 2, 3, 4]) {
      await expect(tile(lane).getByRole('alert')).toHaveText(/^Refused: .+/);
    }

    // Collection (FR-HUB-007): the ended sessions of the lanes open in the
    // History of the hub. The hub collects every 10 s.
    await expect
      .poll(
        async () => {
          const answer = await request.get(`${hub.base}/api/v1/history/sessions`);
          return ((await answer.json()) as unknown[]).length;
        },
        { timeout: 30_000 },
      )
      .toBeGreaterThanOrEqual(4);
    // The results of the day (FR-HUB-011): the copies on the hub, also of an earlier relay.
    type Day = { sessions: { id: string; shots: unknown[] }[]; unreadable: number };
    const span = 'from=2020-01-01T00:00:00Z&to=2999-01-01T00:00:00Z';
    const results = async (base: string) =>
      (await (await request.get(`${base}/api/v1/history/results?${span}`)).json()) as Day;
    const day = await results(hub.base);
    expect(day.unreadable).toBe(0);
    // Each copy has the shots of its lane.
    const onLanes = new Map(
      (await Promise.all(stations.map((station) => results(station.base))))
        .flatMap((lane) => lane.sessions)
        .map((session) => [session.id, session.shots]),
    );
    for (const session of day.sessions) expect(session.shots).toEqual(onLanes.get(session.id));
    const scored = day.sessions.filter((session) => session.shots.length > 0);
    expect(scored.length).toBeGreaterThanOrEqual(4);
    await page.getByRole('button', { name: 'Results', exact: true }).click();
    await page.getByLabel('Sessions').selectOption('Of one day');
    await expect(ranking.getByRole('columnheader', { name: 'Start' }).first()).toBeVisible();
    // The stored sessions and, after its first shot, the present session of
    // each lane. Later shots add no row, so the count is then stable.
    const rows = scored.length + stations.length;
    await expect(ranking.locator('tbody tr')).toHaveCount(rows, { timeout: 30_000 });
    await expect(ranking.getByText('On the lane')).toHaveCount(stations.length);
    await expect(ranking.locator(`tr[data-station="${scored[0].id}"]`)).toBeVisible();
    // The files of the results (FR-HUB-012).
    const saved = page.waitForEvent('download');
    await page.getByLabel('Export').selectOption('Results (CSV)');
    const file = await saved;
    expect(file.suggestedFilename()).toMatch(/^results-\d{4}-\d{2}-\d{2}\.csv$/);
    const lines = readFileSync(await file.path(), 'utf8')
      .trim()
      .split('\r\n');
    expect(lines).toHaveLength(rows + 1);
    expect(lines[0]).toMatch(/^event,ranked_by,place,shooter,/);
    // The share image of the ranking (FR-HUB-018).
    await page.getByRole('button', { name: 'Share image' }).click();
    const share = page.getByRole('dialog', { name: 'Share image' });
    await share.getByLabel('Name of the competition').fill('Club championship');
    const picture = page.waitForEvent('download');
    await share.getByRole('button', { name: 'Save image' }).click();
    expect((await picture).suggestedFilename()).toMatch(/^results-\d{4}-\d{2}-\d{2}\.png$/);
    await share.getByRole('button', { name: 'Close' }).click();
    // On paper, the list has a title and no controls.
    await page.emulateMedia({ media: 'print' });
    await expect(page.getByRole('heading', { name: /^Results, / })).toBeVisible();
    await expect(page.getByLabel('Sessions')).toBeHidden();
    await expect(ranking.locator('tbody tr').first()).toBeVisible();
    await page.emulateMedia({ media: null });
    await page.getByLabel('Day', { exact: true }).fill('2020-01-01');
    await expect(page.getByText('No session with a scored shot on this day.')).toBeVisible();
    await page.getByLabel('Sessions').selectOption('On the lanes now');
    await page.getByRole('button', { name: 'History', exact: true }).click();
    await expect(page.locator('button.history-session').filter({ hasText: 'Lane 1' }).first()).toBeVisible({
      timeout: 10_000,
    });
    // The network settings of the hub: LAN access and mDNS (FR-NET-001).
    await page.getByRole('button', { name: 'Settings', exact: true }).click();
    await expect(page.getByRole('checkbox', { name: 'LAN access' })).toBeVisible();
    // A tablet and a phone on the range (FR-HUB-019).
    for (const viewport of [
      { width: 820, height: 1180 },
      { width: 390, height: 844 },
    ]) {
      const context = await page
        .context()
        .browser()!
        .newContext({ viewport, hasTouch: true, isMobile: true });
      const touch = await context.newPage();
      await touch.goto(`${hub.base}/`);
      await expect(touch.getByRole('checkbox', { name: 'Select lane 1: Range 1' })).toBeVisible();
      for (const view of ['Lanes', 'Results', 'History', 'Settings']) {
        await touch.getByRole('button', { name: view, exact: true }).click();
        await expect.poll(() => smallTargets(touch, 'main'), { message: view }).toEqual([]);
        expect(await noHorizontalScroll(touch, viewport.width), `${view} ${viewport.width}`).toBe(true);
        // The most important column does not scroll out of the screen (FR-HUB-027).
        if (view === 'Results')
          for (const total of await touch.locator('.hub-ranking-total').all())
            await expect(total).toBeInViewport({ ratio: 1 });
      }
      await context.close();
    }
    // The advanced network settings come with the advanced mode (FR-UI-008).
    const mdns = page.locator('[data-setting-key="network.mdns"]');
    const advanced = page.getByRole('switch', { name: 'Advanced mode' });
    await advanced.uncheck();
    await expect(mdns).toBeHidden();
    await advanced.check();
    await expect(mdns).toBeVisible();
    // The shooters of the start list: a corrected name applies to the next session (FR-SES-013).
    await page.getByRole('button', { name: 'Edit Ana', exact: true }).click();
    await page.getByRole('textbox', { name: 'Name', exact: true }).fill('Ana K.');
    await page.getByRole('button', { name: 'Save shooter' }).click();
    await expect(page.getByRole('button', { name: 'Edit Ana K.' })).toBeVisible();
    await page.getByRole('button', { name: 'Lanes', exact: true }).click();
    await expect(tile(1).getByRole('status')).toHaveText('Connected');

    // The hub reads the clock of each lane. A wrong clock shows on the tile
    // of the lane, and a wrong clock of the hub above the tiles.
    const list = '**/api/v1/hub/stations';
    type List = { time_unix_ms: number; stations: { lane: number; clock_difference_ms: number | null }[] };
    const real = (await (await request.get(`${hub.base}/api/v1/hub/stations`)).json()) as List;
    expect(real.stations.map((entry) => entry.clock_difference_ms)).toEqual([0, 0, 0, 0]);
    await page.route(list, (route) => {
      const stations = real.stations.map((entry) =>
        entry.lane === 1 ? { ...entry, clock_difference_ms: -3 * 24 * 3_600_000 } : entry,
      );
      return route.fulfill({ json: { ...real, stations, time_unix_ms: Date.now() + 2 * 3_600_000 } });
    });
    await expect(tile(1).getByText('is 3 days behind the hub')).toBeVisible({ timeout: 10_000 });
    await expect(tile(2).getByText('behind the hub')).toHaveCount(0);
    await expect(page.getByText('The clock of the hub is 2 h ahead')).toBeVisible();
    await page.unroute(list);
    await expect(tile(1).getByText('behind the hub')).toHaveCount(0, { timeout: 10_000 });

    // A stopped station: "Connection lost" and the time of the last data.
    await stop(stations[2]);
    processes.splice(processes.indexOf(stations[2]), 1);
    await expect(tile(3).getByRole('status')).toHaveText('Connection lost', { timeout: 20_000 });
    await expect(tile(3).locator('.hub-time')).toHaveCount(0);
    await expect(tile(3).getByText(/^Connection lost\. Last data at /)).toBeVisible();
    await expect(tile(1).getByRole('status')).toHaveText('Connected');
    expect(ids).toHaveLength(4);
    // The hub does not know if this lane did a command (FR-HUB-023).
    await range.getByRole('button', { name: 'Clear selection' }).click();
    await tile(3).getByRole('checkbox').check();
    await range.getByRole('button', { name: 'Pause', exact: true }).click();
    await expect(tile(3).getByRole('alert')).toHaveText(/^No answer: .+/, { timeout: 15_000 });
    await expect(result).toHaveText('Pause: applied on 0 of 1 lanes.');

    // The user removes the stopped station (FR-HUB-002).
    await expect(tile(1).getByRole('button', { name: 'Remove from the list' })).toHaveCount(0);
    await tile(3).getByRole('button', { name: 'Remove from the list' }).click({ timeout: 40_000 });
    await tile(3).getByRole('button', { name: 'Remove Range 3' }).click();
    await expect(tiles).toHaveCount(3);
    await expect(board.locator('tbody tr')).toHaveCount(3);
  } finally {
    for (const started of processes) await stop(started);
  }
});

test('FR-HUB-025 20 lanes fit the screen, and the hub lists the lanes with a problem', async ({
  page,
  request,
}) => {
  const hub = await startProcess(request, ['--hub'], { network: { mdns: false } });
  try {
    // The answers of 20 lanes: 20 station processes are too much for a CI runner.
    const stations = Array.from({ length: 20 }, (_, index) => ({
      station_id: `lane-${index + 1}`,
      name: `Range ${index + 1}`,
      lane: index + 1,
      address: '127.0.0.1',
      port: 9,
      state: 'online',
      last_seen_unix_ms: Date.now(),
      source: 'manual',
      paired: true,
      collect: { failed: 0, conflicts: 0, error: null },
      clock_difference_ms: 0,
    }));
    await page.route('**/api/v1/hub/stations', (route) =>
      route.fulfill({ json: { stations, time_unix_ms: Date.now() } }),
    );
    const target = 'issf_10m_air_pistol';
    const face: unknown = await (await request.get(`${hub.base}/api/v1/targets/${target}`)).json();
    await page.route('**/api/v1/hub/stations/*/targets/*', (route) => route.fulfill({ json: face }));
    let camera = 'lost';
    await page.routeWebSocket('**/api/v1/hub/stations/*/ws', (socket) => {
      const send = (message: unknown) => socket.send(JSON.stringify(message));
      const devices = () => ({
        camera: socket.url().includes('/lane-17/') ? camera : 'ok',
        microphone: 'ok',
      });
      socket.onMessage((message) => {
        const { type } = JSON.parse(String(message)) as { type: string };
        // The page sends a ping each few seconds.
        if (type === 'hello') {
          send({ type: 'welcome', data: { epoch: 'many', channels: {}, role: 'coach', permissions: [] } });
          const timer = { kind: 'free', label: 'Match', remaining_us: 60_000_000, timer_running: false };
          send({
            type: 'state',
            data: { status: 'running', input_mode: 'camera', target_id: target, timer },
          });
        }
        send({ type: 'perf', data: { devices: devices() } });
      });
    });
    // The page area of a browser on a screen of 1920×1080 px.
    await page.setViewportSize({ width: 1920, height: 950 });
    await page.goto(`${hub.base}/`);
    const tiles = page.getByRole('region', { name: 'Lanes' }).getByRole('article');
    await expect(tiles).toHaveCount(20);
    await expect(tiles.getByRole('status').filter({ hasText: /^Connected$/ })).toHaveCount(20);
    await expect(tiles.last().getByText('Match')).toBeVisible();
    const troubles = page.getByRole('navigation', { name: 'Lanes with a problem' });
    await expect(troubles.getByRole('button')).toHaveText(['Lane 17: camera lost']);
    const last = await tiles.last().boundingBox();
    expect(last!.y + last!.height).toBeLessThanOrEqual(950);

    // On a tablet, the button shows the tile.
    await page.setViewportSize({ width: 820, height: 600 });
    const lane17 = page.getByRole('article', { name: 'Lane 17: Range 17' });
    await expect(lane17).not.toBeInViewport();
    await troubles.getByRole('button', { name: 'Lane 17: camera lost' }).click();
    await expect(lane17).toBeInViewport();
    expect(await noHorizontalScroll(page, 820)).toBe(true);
    camera = 'ok';
    await expect(troubles).toHaveCount(0, { timeout: 15_000 });
  } finally {
    await stop(hub);
  }
});

test('FR-UI-009 FR-UI-013 the hub has the one control style, and long names fit on a phone', async ({
  page,
  request,
}) => {
  const hub = await startProcess(request, ['--hub'], { network: { mdns: false } });
  try {
    const name = 'W'.repeat(40);
    const stations = ['a', 'b'].map((id) => ({
      station_id: id,
      name: `${id}${name.slice(1)}`,
      lane: 1,
      address: '127.0.0.1',
      port: 9,
      state: 'online',
      last_seen_unix_ms: Date.now(),
      source: 'manual',
      paired: id === 'b',
      collect: { failed: 0, conflicts: 0, error: null },
      clock_difference_ms: 0,
    }));
    await page.route('**/api/v1/hub/stations', (route) =>
      route.fulfill({ json: { stations, time_unix_ms: Date.now() } }),
    );
    await page.goto(`${hub.base}/`);
    // One tile has the PIN form, one is a paired lane without a connection.
    await expect(page.getByRole('button', { name: 'Pair', exact: true })).toBeVisible();
    await expect(page.getByRole('alert').filter({ hasText: name.slice(1) })).toBeVisible();
    for (const view of ['Lanes', 'Results', 'Settings']) {
      await page.getByRole('button', { name: view, exact: true }).click();
      expect(await controlFindings(page), view).toEqual([]);
      // A button without the style has the look of the browser.
      const plain = await page
        .locator('.hub-view button:visible:not([role="tab"])')
        .evaluateAll((buttons) =>
          buttons.filter((b) => getComputedStyle(b).borderStyle === 'outset').map((b) => b.textContent),
        );
      expect(plain, view).toEqual([]);
      for (const width of [1280, 820, 390]) {
        await page.setViewportSize({ width, height: 800 });
        await expect
          .poll(() => noHorizontalScroll(page, width), { message: `${view} at ${width} px` })
          .toBe(true);
      }
      await page.setViewportSize({ width: 1280, height: 800 });
    }
  } finally {
    await page.unrouteAll({ behavior: 'ignoreErrors' });
    await stop(hub);
  }
});
