import { spawn } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext, type Locator, type Page } from '@playwright/test';
import { removeFolder, stopProcess } from './stationProcess';
import { openSettings } from './settingsNav';
import { practiceAppSettings } from './appSettings';

// The calibration wizard UI (FR-CAL-007, docs/13 §7.5) against the
// simulator. Each test starts its own station on a free port with the `cal_*` scenario
// of its step and a temporary library, so the wizard stores versions. The
// scenario script runs on session time, and the wizard start creates the
// session, so the script starts with the step.
const scenarios = join(process.cwd(), '..', 'testdata', 'scenarios');
const binary = join(process.cwd(), '..', 'target', 'debug', 'oosst-station');

type Scenario = Record<string, unknown> & { script: { path: { t_s: number; x_mm: number; y_mm: number }[] } };

function readScenario(name: string): Scenario {
  return JSON.parse(readFileSync(join(scenarios, name), 'utf8')) as Scenario;
}

/**
 * The scenario at 50 fps and 320×240 px. The aiming gate needs 300 ms of
 * continuous tracking before each shot. At this frame rate the simulated
 * camera does not fall behind on a loaded test machine.
 */
function light(scenario: Scenario): Scenario {
  return { ...scenario, fps: 50, resolution: [320, 240] };
}

/** Writes a scenario to a temporary file and returns its path. */
function writeScenario(folder: string, scenario: object): string {
  const file = join(folder, 'scenario.json');
  writeFileSync(file, JSON.stringify(scenario));
  return file;
}

interface Station {
  base: string;
  folder: string;
  stop: () => Promise<void>;
}

/** A free local TCP port. A fixed port can still belong to the station of an earlier test. */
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

/**
 * Starts a station in simulator mode. With `defaultLibrary`, the station
 * uses the default library of a temporary data folder, so the wizard does
 * not store its results.
 */
async function startStation(
  request: APIRequestContext,
  scenario: (folder: string) => string,
  defaultLibrary = false,
): Promise<Station> {
  const folder = join(tmpdir(), `oosst-e2e-wizard-${randomUUID()}`);
  mkdirSync(folder, { recursive: true });
  const port = await freePort();
  const env: NodeJS.ProcessEnv = {
    ...process.env,
    OOSST_PORT: String(port),
    OOSST_SETTINGS_PATH: join(folder, 'settings.json'),
    OOSST_APP_SETTINGS_PATH: practiceAppSettings(join(folder, 'app.json')),
  };
  if (defaultLibrary) {
    delete env.OOSST_HISTORY_PATH;
    env.XDG_DATA_HOME = folder;
  } else env.OOSST_HISTORY_PATH = join(folder, 'oosst.db');
  const child = spawn(binary, ['--no-open', '--port', String(port), '--simulate', scenario(folder)], {
    env,
    stdio: 'ignore',
  });
  const base = `http://127.0.0.1:${port}`;
  // The station must answer, and it must be this process.
  await expect
    .poll(
      async () => {
        if (child.exitCode !== null) return 'exited';
        return (await request.get(`${base}/api/v1/info`).catch(() => null))?.ok() ? 'ready' : 'starting';
      },
      { timeout: 30_000 },
    )
    .toBe('ready');
  return {
    base,
    folder,
    stop: async () => {
      await stopProcess(child);
      removeFolder(folder);
    },
  };
}

/** Opens Settings and returns the wizard region. */
async function openWizard(page: Page, base: string): Promise<Locator> {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.goto(`${base}/`);
  await openSettings(page, 'Calibration');
  const wizard = page.getByRole('region', { name: 'Calibration wizard' });
  await expect(wizard.getByRole('button', { name: 'Start wizard' })).toBeEnabled();
  return wizard;
}

/** Starts one step alone from the wizard panel. */
async function startStep(wizard: Locator, step: string) {
  await wizard.getByLabel('Steps').selectOption({ label: step });
  await wizard.getByRole('button', { name: 'Start wizard' }).click();
  await expect(wizard.getByRole('list', { name: 'Wizard steps' })).toContainText(`${step} · active`);
  await expect(wizard.getByRole('img', { name: 'Live frame from the wizard camera' })).toBeVisible();
}

/** Accepts the step, checks the stored version and closes the wizard. */
async function acceptAndClose(wizard: Locator, reason: string) {
  await wizard.getByRole('button', { name: 'Accept' }).click();
  await expect(wizard).toContainText(`Calibration version stored (${reason}).`);
  await expect(wizard).toContainText('All steps are complete.');
  await wizard.getByRole('button', { name: 'Close wizard' }).click();
  await expect(wizard.getByRole('button', { name: 'Start wizard' })).toBeVisible();
}

const versions = (page: Page) =>
  page
    .getByRole('region', { name: 'Orientation by hand', exact: true })
    .getByRole('list', { name: 'Calibration versions' });

test('FR-CAL-002 FR-CAL-007 wizard orientation step proposes the mirror and stores a version', async ({
  page,
  request,
}) => {
  test.setTimeout(90_000);
  // The camera is mirrored horizontally: the right move gives −x.
  const station = await startStation(request, (folder) =>
    writeScenario(folder, {
      ...readScenario('cal_right_up.json'),
      orientation: { rotate: 0, mirror_h: true, mirror_v: false },
    }),
  );
  try {
    const wizard = await openWizard(page, station.base);
    await startStep(wizard, 'Orientation');
    const screen = wizard.getByRole('group', { name: 'Orientation' });
    await expect(screen).toContainText('Then move the muzzle to the right and hold it still.');
    await expect(wizard.getByRole('button', { name: 'Accept' })).toBeDisabled();
    await expect(screen.getByRole('listitem').filter({ hasText: 'Right move gives +x' })).toContainText(
      'Fail',
      {
        timeout: 30_000,
      },
    );
    await expect(screen.getByRole('listitem').filter({ hasText: 'Up move gives +y' })).toContainText('Pass');
    await expect(screen).toContainText(
      'Proposal: rotation 0° · mirror horizontally yes · mirror vertically no',
    );
    // The summary shows the change of the orientation (docs/13 §7.5).
    await wizard.getByRole('button', { name: 'Accept' }).click();
    const summary = wizard.getByRole('region', { name: 'Calibration summary' });
    const mirror = summary.getByRole('row').filter({ hasText: 'orientation.mirror_h' });
    await expect(mirror.getByRole('cell')).toHaveText(['orientation.mirror_h', 'false', 'true']);
    await wizard.getByRole('button', { name: 'Close wizard' }).click();
    await expect(versions(page).getByRole('listitem').first()).toContainText('wizard');
  } finally {
    await station.stop();
  }
});

test('FR-CAL-007 FR-CAL-003 chained wizard shows the image-quality checks, accepts them, skips and stops without storage', async ({
  page,
  request,
}) => {
  test.setTimeout(90_000);
  const station = await startStation(request, () => join(scenarios, 'cal_right_up.json'), true);
  try {
    const wizard = await openWizard(page, station.base);
    await wizard.getByRole('button', { name: 'Start wizard' }).click();
    const steps = wizard.getByRole('list', { name: 'Wizard steps' });
    await expect(steps.getByRole('listitem')).toHaveText([
      'Device and mode check · active',
      'Orientation · pending',
      'Image quality · pending',
      'Scale lock · pending',
      'Roll · pending',
      'A/V tap test · pending',
      'MPI zero · pending',
      'Teach your shots · pending',
    ]);
    // Simulator mode with the default library: the wizard stores nothing.
    await expect(wizard).toContainText('The result is not stored: Simulator mode uses the default library.');
    // The simulated camera delivers its rate and has steady light. Its
    // automatic exposure gives only advice (docs/13 §7.5 step 1).
    const camera = wizard.getByRole('list', { name: 'Camera checks' }).getByRole('listitem');
    await expect(camera.filter({ hasText: /^Frame rate/ })).toContainText('Pass', { timeout: 20_000 });
    await expect(camera.filter({ hasText: 'Light without flicker' })).toContainText('Pass', {
      timeout: 20_000,
    });
    await expect(camera.filter({ hasText: 'Manual exposure' })).toContainText('Advice');
    await wizard.getByRole('button', { name: 'Accept' }).click();
    await expect(steps.getByRole('listitem').first()).toHaveText('Device and mode check · passed');
    await expect(steps).toContainText('Orientation · active');
    await wizard.getByRole('button', { name: 'Skip step' }).click();
    const screen = wizard.getByRole('group', { name: 'Image quality' });
    await expect(steps.getByRole('listitem').nth(1)).toHaveText('Orientation · skipped');
    // The station measures the tracked circle of the simulated camera
    // (FR-CAL-003, docs/10 §6.2).
    const checks = screen.getByRole('list', { name: 'Image-quality checks' });
    await expect(checks).toContainText('Sharpness: edge width', { timeout: 20_000 });
    await expect(checks).toContainText(/target below \d+\.\d px/);
    await expect(checks).toContainText('Contrast');
    // The simulated camera reports no exposure time: the blur has no value, and it does not fail.
    await expect(checks.getByRole('listitem').filter({ hasText: 'Motion blur at 50 mm/s' })).toContainText(
      'No value',
    );
    await expect(screen).toContainText('The camera does not report its exposure time');
    await expect(checks).toContainText('Frame rate');
    await expect(checks.getByRole('listitem')).toHaveCount(4);
    await expect(screen.getByRole('meter', { name: 'Focus' })).toBeVisible();
    // The step only advises: Accept passes it.
    await wizard.getByRole('button', { name: 'Accept' }).click();
    await expect(steps.getByRole('listitem').nth(2)).toHaveText('Image quality · passed');
    await expect(steps).toContainText('Scale lock · active');
    await expect(wizard.getByRole('group', { name: 'Scale lock' })).toContainText(
      'Aim at the target and hold the gun still for at least 1 s.',
    );
    // Skip to the last step. The teach step has the teach buttons of the
    // microphone page, and the end shows the summary (docs/13 §7.5).
    for (const step of ['Roll', 'A/V tap test', 'MPI zero', 'Teach your shots']) {
      await wizard.getByRole('button', { name: 'Skip step' }).click();
      await expect(steps).toContainText(`${step} · active`);
    }
    await expect(wizard.getByRole('button', { name: 'Teach live shot' })).toBeVisible();
    await expect(wizard.getByRole('button', { name: 'Accept' })).toBeDisabled();
    await wizard.getByRole('button', { name: 'Skip step' }).click();
    const summary = wizard.getByRole('region', { name: 'Calibration summary' });
    await expect(summary).toContainText('All steps are complete.');
    await expect(summary.getByRole('table')).toContainText('No change');
    await wizard.getByRole('button', { name: 'Close wizard' }).click();
    await expect(wizard.getByRole('button', { name: 'Start wizard' })).toBeVisible();
    const wizardRuns = async () =>
      (
        (await (await request.get(`${station.base}/api/v1/calibration/wizard`)).json()) as {
          active: boolean;
        }
      ).active;
    expect(await wizardRuns()).toBe(false);
    // The end of the wizard leads to the Live view with one button.
    await startStep(wizard, 'Teach your shots');
    await wizard.getByRole('button', { name: 'Skip step' }).click();
    await wizard.getByRole('button', { name: 'Open the Live view' }).click();
    await expect(page.locator('.live-grid')).toBeVisible();
    expect(await wizardRuns()).toBe(false);
  } finally {
    await station.stop();
  }
});

test('FR-CAL-004 NFR-ACC-003 wizard scale lock shows the IQR report and the setup range, and stores the locked scale', async ({
  page,
  request,
}) => {
  test.setTimeout(90_000);
  const station = await startStation(request, () => join(scenarios, 'cal_scale_lock.json'));
  try {
    const wizard = await openWizard(page, station.base);
    await startStep(wizard, 'Scale lock');
    const screen = wizard.getByRole('group', { name: 'Scale lock' });
    await expect(screen).toContainText(
      /\d+ detections in \d+\.\d s · median radius [\d.]+ px · IQR [\d.]+ px/,
      {
        timeout: 30_000,
      },
    );
    // The scenario has 2.0 px/mm and R_ref = 59.5 / 2 mm.
    await expect(screen).toContainText(/Locked scale (1\.99|2\.00)\d* px\/mm \(R_ref 29\.75 mm\)/);
    await expect(screen.getByRole('listitem').filter({ hasText: 'Spread 2 % or less' })).toContainText(
      'Pass',
    );
    // NFR-ACC-003: the black disc is 59.5 mm × 2.0 px/mm = 119 px wide, more than the 60 px minimum.
    const range = screen.getByRole('listitem').filter({ hasText: '(60 px or more)' });
    await expect(range).toContainText(/Black disc 11[89] px wide/);
    await expect(range).toContainText('Pass');
    await acceptAndClose(wizard, 'wizard');
  } finally {
    await station.stop();
  }
});

test('FR-CAL-017 a dry shot accepts the scale lock without a click', async ({ page, request }) => {
  test.setTimeout(90_000);
  const station = await startStation(request, (folder) =>
    writeScenario(folder, {
      ...light(readScenario('cal_scale_lock.json')),
      px_per_mm: 1.7,
      duration_s: 12,
      shots: { count: 2, fire_mode: 'air' },
      audio: { rate: 48000, click_db: -12, noise_db: -60, av_offset_ms: 0 },
      // The gun is down at the first sound and in the aim at the second.
      script: {
        path: [
          { t_s: 0, x_mm: 0, y_mm: -300 },
          { t_s: 5, x_mm: 0, y_mm: -300 },
          { t_s: 5.5, x_mm: 3, y_mm: -2 },
        ],
        shots: [{ t_s: 2 }, { t_s: 9.5 }],
      },
    }),
  );
  try {
    const wizard = await openWizard(page, station.base);
    await startStep(wizard, 'Scale lock');
    await expect(wizard).toContainText('hold your aim and dry fire');
    await expect(wizard.getByRole('alert')).toContainText('the target was not in view long enough', {
      timeout: 15_000,
    });
    await expect(wizard).toContainText(
      'Trigger detected: Scale lock accepted. Calibration version stored (wizard).',
      { timeout: 20_000 },
    );
    await expect(wizard).toContainText('All steps are complete.');
    // The page shows the new version without a reload.
    await wizard.getByRole('button', { name: 'Close wizard' }).click();
    await expect(versions(page).getByRole('listitem').first()).toContainText('wizard');
  } finally {
    await station.stop();
  }
});

test('FR-CAL-007 the wizard calibrates a new station that has no scale', async ({ page, request }) => {
  test.setTimeout(120_000);
  const station = await startStation(request, (folder) => {
    const scenario = readScenario('cal_scale_lock.json');
    // The camera has no calibration, as after an installation.
    return writeScenario(folder, { ...scenario, camera: { calibrated: false } });
  });
  try {
    const wizard = await openWizard(page, station.base);
    // The wizard comes before the manual values.
    const manual = page.getByRole('heading', { name: 'Orientation by hand' });
    const preview = page.getByRole('region', { name: 'Camera preview' });
    await expect(preview).toBeVisible();
    expect((await wizard.boundingBox())!.y).toBeLessThan((await manual.boundingBox())!.y);
    await expect(wizard.getByLabel('Target')).toHaveValue('issf_10m_air_pistol');
    await wizard.getByRole('button', { name: 'Start wizard' }).click();
    const steps = wizard.getByRole('list', { name: 'Wizard steps' });
    // The running wizard has its own preview. The page shows no second one,
    // no manual scale lock and no banner that sends the user to this page.
    await expect(steps).toBeVisible();
    await expect(preview).toBeHidden();
    await expect(page.getByRole('button', { name: 'Lock scale' })).toBeHidden();
    await expect(page.getByText('Calibration missing for this camera and target.')).toBeHidden();
    const skip = wizard.getByRole('button', { name: 'Skip step' });
    await expect(steps).toContainText('Device and mode check · active');
    await skip.click();
    await expect(steps).toContainText('Orientation · active');
    await skip.click();
    await expect(steps).toContainText('Image quality · active');
    await wizard.getByRole('button', { name: 'Accept' }).click();
    // The scale lock is necessary: the later steps need the scale.
    await expect(steps).toContainText('Scale lock · active');
    await expect(skip).toBeDisabled();
    const screen = wizard.getByRole('group', { name: 'Scale lock' });
    await expect(screen).toContainText(/Locked scale (1\.99|2\.00)\d* px\/mm/, { timeout: 30_000 });
    // Before the scale lock, the wizard does not say that the station is ready.
    const ready = wizard.getByText('The station is ready to measure shots.');
    const openLive = wizard.getByRole('button', { name: 'Open the Live view' });
    await expect(wizard.getByRole('button', { name: 'Stop wizard' })).toBeVisible();
    await expect(ready).toBeHidden();
    await expect(openLive).toBeHidden();
    await wizard.getByRole('button', { name: 'Accept' }).click();
    await expect(wizard).toContainText('Calibration version stored (wizard).');
    await expect(steps).toContainText('Roll · active');
    await expect(skip).toBeEnabled();
    // The other steps are optional: the user can train now.
    await expect(ready).toBeVisible();
    await expect(wizard.getByRole('button', { name: 'Close wizard' })).toBeVisible();
    await openLive.click();
    await expect(page.locator('.live-grid')).toBeVisible();
    // The session continues with aim points.
    await expect
      .poll(async () => {
        const session = await (await request.get(`${station.base}/api/v1/session`)).json();
        return `${session.status} ${session.aiming_state}`;
      })
      .toBe('running TRACKING');
  } finally {
    await station.stop();
  }
});

test('FR-UI-010 the start guide opens a demo with one click, and the next step of the camera setup', async ({
  page,
  request,
}) => {
  test.setTimeout(90_000);
  const station = await startStation(request, (folder) =>
    writeScenario(folder, { ...readScenario('cal_scale_lock.json'), camera: { calibrated: false } }),
  );
  try {
    await page.goto(station.base);
    const guide = page.getByRole('region', { name: 'Get started' });
    const steps = guide.getByRole('list', { name: 'Steps of the camera setup' }).getByRole('listitem');
    await expect(steps).toHaveText(['Camera(done)', 'Microphone(done)', 'Calibration(open)']);
    // The guide tells the next step, so the page has no second line for it.
    await expect(page.getByRole('button', { name: 'Open settings' })).toHaveCount(0);
    await guide.getByRole('button', { name: 'Calibrate' }).click();
    await expect(page.getByRole('button', { name: 'Start wizard' })).toBeVisible();
    await page.getByRole('tab', { name: 'Live', exact: true }).click();

    // The demo runs at once, without the New session dialog.
    // On a phone, the page moves so that the notice and the full target show.
    const laptop = page.viewportSize()!;
    await page.setViewportSize({ width: 390, height: 844 });
    await guide.getByRole('button', { name: 'Try a demo' }).click();
    const notice = page.getByRole('region', { name: 'About the demo' });
    await expect(notice).toContainText('This is a demo with a simulated shooter');
    await expect(guide).toBeHidden();
    await expect(notice).toBeInViewport({ ratio: 1 });
    await expect(page.locator('.live-grid canvas.target-canvas')).toBeInViewport({ ratio: 1 });
    // On a laptop, the shot table that the notice names stays on the screen.
    await page.setViewportSize({ width: 1366, height: 768 });
    const firstShot = page.locator('.live-side .shots-section tbody tr').first();
    await expect(firstShot).toBeInViewport({ ratio: 1, timeout: 30_000 });
    await expect(notice).toBeInViewport({ ratio: 1 });
    await page.setViewportSize(laptop);
    const session = async () =>
      (await (await request.get(`${station.base}/api/v1/session`)).json()) as {
        status: string;
        input_mode: string;
      };
    expect(await session()).toMatchObject({ status: 'running', input_mode: 'simulator' });
    await expect(page.getByTestId('summary-shots')).not.toHaveText('0', { timeout: 30_000 });
    await notice.getByRole('button', { name: 'End the demo and set up my camera' }).click();
    await expect(page.getByRole('heading', { level: 1, name: 'Camera' })).toBeVisible();
    await expect.poll(async () => (await session()).status).toBe('ended');
  } finally {
    await station.stop();
  }
});

test('FR-UI-010 FR-PRO-003 a station with simulated devices is ready, and its guide has the demo only', async ({
  page,
  request,
}) => {
  const station = await startStation(request, (folder) =>
    writeScenario(folder, readScenario('cal_scale_lock.json')),
  );
  try {
    await page.goto(station.base);
    const guide = page.getByRole('region', { name: 'Get started' });
    await expect(guide.getByRole('button', { name: 'Try a demo' })).toBeVisible();
    await expect(guide.getByRole('list', { name: 'Steps of the camera setup' })).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Open settings' })).toHaveCount(0);
    await page.locator('[data-readiness-indicator]').click();
    const item = page.locator('[data-readiness-item="calibration"]');
    await expect(item).toContainText('The simulated camera needs no calibration.');
  } finally {
    await station.stop();
  }
});

test('FR-UI-010 a hidden start guide stays hidden, and the readiness line comes back', async ({
  page,
  request,
}) => {
  const station = await startStation(request, (folder) =>
    writeScenario(folder, { ...readScenario('cal_scale_lock.json'), camera: { calibrated: false } }),
  );
  try {
    await page.goto(station.base);
    const guide = page.getByRole('region', { name: 'Get started' });
    await guide.getByRole('button', { name: 'Hide this guide' }).click();
    await expect(page.getByRole('button', { name: 'Open settings' })).toHaveCount(1);
    await page.reload();
    await expect(page.getByRole('button', { name: 'Open settings' })).toHaveCount(1);
    await expect(guide).toBeHidden();
  } finally {
    await station.stop();
  }
});

/** The horizontal sweep, then the vertical sweep (the station test `roll_scenario`). */
function sweeps(folder: string): string {
  const scenario = readScenario('cal_sweep_horizontal.json');
  const vertical = readScenario('cal_sweep_vertical.json');
  const end = scenario.duration_s as number;
  const path = scenario.script.path;
  const last = path[path.length - 1];
  const next = vertical.script.path;
  path.push({ t_s: end + 1, x_mm: last.x_mm, y_mm: last.y_mm });
  path.push({ t_s: end + 1.5, x_mm: next[0].x_mm, y_mm: next[0].y_mm });
  for (const point of next) path.push({ ...point, t_s: point.t_s + end + 3 });
  scenario.duration_s = end + 3 + (vertical.duration_s as number) + 1;
  return writeScenario(folder, scenario);
}

test('FR-CAL-005 wizard roll step shows the sweep phases and the vertical check', async ({
  page,
  request,
}) => {
  test.setTimeout(90_000);
  const station = await startStation(request, sweeps);
  try {
    const wizard = await openWizard(page, station.base);
    await startStep(wizard, 'Roll');
    const screen = wizard.getByRole('group', { name: 'Roll' });
    await expect(screen).toContainText('Sweep the muzzle left and right along a horizontal line');
    await expect(screen).toContainText('Now sweep the muzzle up and down', { timeout: 30_000 });
    const check = screen.getByRole('listitem').filter({ hasText: 'Vertical axis' });
    await expect(check).toContainText('Pass', { timeout: 30_000 });
    // AT-CAL-08: the scenario camera roll is 7°.
    await expect(screen).toContainText(/Roll (6\.[5-9]|7\.[0-4])\d*° from \d+ samples/);
    await acceptAndClose(wizard, 'wizard');
  } finally {
    await station.stop();
  }
});

test('FR-CAL-006 wizard tap test shows the taps, the median offset, the MAD and the accept rule', async ({
  page,
  request,
}) => {
  test.setTimeout(90_000);
  const station = await startStation(request, () => join(scenarios, 'cal_taps_8.json'));
  try {
    const wizard = await openWizard(page, station.base);
    await startStep(wizard, 'A/V tap test');
    const screen = wizard.getByRole('group', { name: 'A/V tap test' });
    await expect(screen).toContainText('Tap the barrel lightly 6 times');
    // The scenario video is 12 ms after the sound, with 1 ms jitter. The
    // result updates after each tap: wait for the result of 6 taps. The
    // scenario has 8 taps, because a busy computer can lose the camera
    // frames of a tap, and the step then does not use its sound.
    await expect(screen).toContainText(/A\/V offset 1[1-3]\.\d ms · MAD \d\.\d ms · [6-8] taps/, {
      timeout: 30_000,
    });
    await expect
      .poll(() => screen.getByRole('list', { name: 'Taps' }).getByRole('listitem').count())
      .toBeGreaterThanOrEqual(6);
    await expect(screen.getByRole('list', { name: 'Taps' }).getByRole('listitem').first()).toContainText(
      /Tap 1 · video − audio 1[0-4]\.\d ms/,
    );
    await expect(
      screen.getByRole('listitem').filter({ hasText: 'Accept rule: 5 or more taps and MAD 3.0 ms or less' }),
    ).toContainText('Pass');
    await acceptAndClose(wizard, 'wizard');
  } finally {
    await station.stop();
  }
});

test('FR-CAL-010 wizard MPI zero shows the calibration shots and the zero change', async ({
  page,
  request,
}) => {
  test.setTimeout(90_000);
  const station = await startStation(request, (folder) =>
    writeScenario(folder, light(readScenario('cal_shots.json'))),
  );
  try {
    const patched = await request.patch(`${station.base}/api/v1/settings/app`, {
      data: { calibration: { mpi_shots: 3 } },
    });
    expect(patched.ok()).toBe(true);
    const wizard = await openWizard(page, station.base);
    await startStep(wizard, 'MPI zero');
    const screen = wizard.getByRole('group', { name: 'MPI zero' });
    await expect(screen).toContainText('Aim at the centre and fire 3 calibration shots.');
    await expect(screen).toContainText('3 of 3 calibration shots', { timeout: 40_000 });
    // AT-CAL-06: shots at (1,1), (3,1) and (2,4) mm move the zero by (−2, −2) mm.
    const two = '(1\\.9\\d|2\\.0\\d)';
    await expect(screen).toContainText(
      new RegExp(`MPI ${two}, ${two} mm · zero change ΔZ -${two}, -${two} mm`),
    );
    await expect(screen).not.toContainText('Large zero change');
    await acceptAndClose(wizard, 'mpi');
    const session = (await (await request.get(`${station.base}/api/v1/session`)).json()) as {
      shots: { kind: string }[];
    };
    expect(session.shots.map((shot) => shot.kind)).toEqual(['calibration', 'calibration', 'calibration']);
  } finally {
    await station.stop();
  }
});

/**
 * E2E-06 (docs/19 §5): two practice shots, then the calibration shots of
 * the MPI zero 30 s later. Between the shots the aim leaves the target, so
 * the trace re-arms.
 */
function e2e06(folder: string): string {
  const scenario = readScenario('cal_shots.json');
  const off = { x_mm: 0, y_mm: -300 };
  const hold = (from: number, to: number, x_mm: number, y_mm: number) => [
    { t_s: from, x_mm, y_mm },
    { t_s: to, x_mm, y_mm },
  ];
  scenario.duration_s = 54;
  scenario.shots = { count: 5, fire_mode: 'air' };
  scenario.script = {
    path: [
      ...hold(0, 2, 1, 1),
      ...hold(2.5, 4.5, off.x_mm, off.y_mm),
      ...hold(5, 6.5, 3, 1),
      ...hold(7, 37.5, off.x_mm, off.y_mm),
      ...hold(38, 40.5, 1, 1),
      ...hold(41, 43, off.x_mm, off.y_mm),
      ...hold(43.5, 45.5, 3, 1),
      ...hold(46, 48, off.x_mm, off.y_mm),
      ...hold(48.5, 50.5, 2, 4),
    ],
    shots: [{ t_s: 1.5 }, { t_s: 6 }, { t_s: 40 }, { t_s: 45 }, { t_s: 50 }],
  } as Scenario['script'];
  return writeScenario(folder, light(scenario));
}

type LiveShot = { number: number; kind: string; x_mm: number; y_mm: number; score_tenths: number };
type LiveSession = { shots: LiveShot[]; corrections: { scope: string; first_shot: number }[] };

test('E2E-06 FR-CAL-012 FR-CAL-011 FR-CAL-010 nudge, last-shot correction for the current series, then MPI zero', async ({
  page,
  request,
}) => {
  test.setTimeout(180_000);
  const station = await startStation(request, e2e06);
  const session = async () =>
    (await (await request.get(`${station.base}/api/v1/session`)).json()) as LiveSession;
  try {
    expect(
      (
        await request.patch(`${station.base}/api/v1/settings/app`, {
          data: { calibration: { mpi_shots: 3 } },
        })
      ).ok(),
    ).toBe(true);
    const created = await request.post(`${station.base}/api/v1/session`, {
      data: { title: 'E2E-06', target_id: 'issf_10m_air_pistol', input_mode: 'camera' },
    });
    expect(created.ok()).toBe(true);
    await expect.poll(async () => (await session()).shots.length, { timeout: 30_000 }).toBe(2);
    const first = (await session()).shots;
    expect(first.map((shot) => shot.kind)).toEqual(['practice', 'practice']);

    // Calibration nudge: 2 mm right for the current series.
    await page.setViewportSize({ width: 1440, height: 1000 });
    await page.goto(`${station.base}/`);
    await page.getByRole('button', { name: 'Calibration nudge pad' }).click();
    const pad = page.getByRole('region', { name: 'Calibration nudge pad' });
    await pad.getByLabel('Nudge step').selectOption('2');
    await pad.getByLabel('Zero change scope').selectOption('series');
    await pad.getByRole('button', { name: 'Nudge right' }).click();
    await expect.poll(async () => (await session()).corrections.length).toBe(1);
    const nudged = await session();
    expect(nudged.corrections[0]).toEqual(expect.objectContaining({ scope: 'series', first_shot: 1 }));
    const dx = nudged.shots[0].x_mm - first[0].x_mm;
    expect(Math.abs(dx)).toBeCloseTo(2, 6);
    for (const [index, shot] of nudged.shots.entries()) {
      expect(shot.x_mm - first[index].x_mm).toBeCloseTo(dx, 6);
      expect(shot.y_mm).toBeCloseTo(first[index].y_mm, 6);
    }
    // The core scores the moved shots again.
    expect(nudged.shots.map((shot) => shot.score_tenths)).not.toEqual(first.map((shot) => shot.score_tenths));
    await pad.getByRole('button', { name: 'Close nudge pad' }).click();

    // Last-shot correction for the current series: the last shot goes to the centre.
    await page.getByRole('button', { name: 'Adjust last shot' }).click();
    const bar = page.getByRole('region', { name: 'Shot correction' });
    const canvas = page.locator('canvas.target-canvas');
    const box = await canvas.boundingBox();
    if (!box) throw new Error('canvas not laid out');
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await expect
      .poll(async () => Math.abs(Number(await canvas.getAttribute('data-correction-x'))))
      .toBeLessThan(0.5);
    const target = {
      x: Number(await canvas.getAttribute('data-correction-x')),
      y: Number(await canvas.getAttribute('data-correction-y')),
    };
    await bar.getByRole('button', { name: 'Apply…' }).click();
    const dialog = page.getByRole('form', { name: 'Apply shot correction' });
    await dialog.getByLabel(/Current series/).check();
    await dialog.getByRole('button', { name: 'Apply correction' }).click();
    await expect(bar).toHaveCount(0);
    const corrected = await session();
    expect(corrected.corrections.at(-1)).toEqual(expect.objectContaining({ scope: 'series', first_shot: 1 }));
    const last = corrected.shots[1];
    expect(last.x_mm).toBeCloseTo(target.x, 6);
    expect(last.y_mm).toBeCloseTo(target.y, 6);
    expect(last.score_tenths).toBeGreaterThanOrEqual(104);
    // The series scope moves the first shot by the same offset.
    expect(corrected.shots[0].x_mm - nudged.shots[0].x_mm).toBeCloseTo(last.x_mm - nudged.shots[1].x_mm, 6);
    expect(corrected.shots[0].y_mm - nudged.shots[0].y_mm).toBeCloseTo(last.y_mm - nudged.shots[1].y_mm, 6);
    await expect(page.locator('.shots-section .table-scroll tbody tr').first()).toContainText(
      (last.score_tenths / 10).toFixed(1),
    );

    // MPI zero from the wizard in a calibration phase of the session.
    await openSettings(page, 'Calibration');
    const wizard = page.getByRole('region', { name: 'Calibration wizard' });
    await startStep(wizard, 'MPI zero');
    const screen = wizard.getByRole('group', { name: 'MPI zero' });
    await expect(screen).toContainText('3 of 3 calibration shots', { timeout: 60_000 });
    await expect(screen).toContainText(/zero change ΔZ -?\d+\.\d\d, -?\d+\.\d\d mm/);
    await acceptAndClose(wizard, 'mpi');
    // The calibration shots do not change the practice results.
    const final = await session();
    expect(final.shots.map((shot) => shot.kind)).toEqual([
      'practice',
      'practice',
      'calibration',
      'calibration',
      'calibration',
    ]);
    const placed = (shots: LiveShot[]) =>
      shots.map(({ x_mm, y_mm, score_tenths }) => ({ x_mm, y_mm, score_tenths }));
    expect(placed(final.shots.slice(0, 2))).toEqual(placed(corrected.shots));

    // The nudge pad shows the zero of the MPI version, and a nudge starts from it (docs/10 §8).
    const version = async () =>
      (
        (await (
          await request.get(
            `${station.base}/api/v1/calibration-profiles/current?target_id=issf_10m_air_pistol`,
          )
        ).json()) as { version: { reason: string; params: { zero_mm: [number, number] } } }
      ).version;
    const mpi = await version();
    expect(mpi.reason).toBe('mpi');
    await page.getByRole('tab', { name: 'Live' }).click();
    await page.getByRole('button', { name: 'Calibration nudge pad' }).click();
    const zeroText = (x: number, y: number) => `${x.toFixed(2)} / ${y.toFixed(2)} mm`;
    await expect(pad.getByLabel('Current zero')).toHaveText(zeroText(...mpi.params.zero_mm));
    await pad.getByLabel('Nudge step').selectOption('0.5');
    await pad.getByRole('button', { name: 'Nudge up' }).click();
    await expect.poll(async () => (await version()).reason).toBe('nudge');
    const nudgedVersion = await version();
    expect(nudgedVersion.params.zero_mm[0]).toBeCloseTo(mpi.params.zero_mm[0], 9);
    expect(nudgedVersion.params.zero_mm[1]).toBeCloseTo(mpi.params.zero_mm[1] + 0.5, 9);
    await expect(pad.getByLabel('Current zero')).toHaveText(zeroText(...nudgedVersion.params.zero_mm));
  } finally {
    await station.stop();
  }
});

/** A free phase with a manual end on `targetId` (FR-MOD-008). */
const swapPhase = (label: string, targetId: string) => ({
  kind: 'free',
  label,
  shot_kind: 'practice',
  duration_s: null,
  max_shots: null,
  series_size: 10,
  accept_shots: true,
  windows: null,
  end_when: ['manual'],
  out_of_window_policy: 'flag',
  signals: [],
  target_id: targetId,
});

test('FR-MOD-008 swap dialog re-locks the scale, and Skip continues without a scale', async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  const station = await startStation(request, (folder) =>
    writeScenario(folder, light(readScenario('cal_scale_lock.json'))),
  );
  try {
    // The simulated camera has a scale only for the 10 m Air Pistol target of the scenario.
    const imported = await request.post(`${station.base}/api/v1/presets/import`, {
      data: {
        schema: 'oosst.preset.v1',
        id: 'swap_copy',
        name: 'Swap copy',
        discipline: '*',
        scoring_totals: 'decimal',
        start: 'auto',
        pause_stops_timer: true,
        auto_end: true,
        phases: [
          swapPhase('First target', 'issf_10m_air_rifle'),
          swapPhase('Second target', 'issf_10m_air_pistol'),
          swapPhase('Third target', 'issf_10m_air_rifle'),
        ],
      },
    });
    expect(imported.status(), await imported.text()).toBe(201);
    const preset = ((await imported.json()) as { id: string }).id;
    await page.setViewportSize({ width: 1440, height: 1000 });
    await page.goto(`${station.base}/`);
    await expect(page.getByText('STATION CONNECTED')).toBeVisible();
    const created = await request.post(`${station.base}/api/v1/session`, {
      data: { title: 'Swap re-lock', target_id: 'issf_10m_air_pistol', input_mode: 'camera', preset },
    });
    expect(created.ok(), await created.text()).toBe(true);
    const next = async () => {
      const response = await request.post(`${station.base}/api/v1/session/action`, {
        data: { name: 'session.phase.next' },
      });
      expect(response.ok(), await response.text()).toBe(true);
    };
    const dialog = page.getByRole('dialog', { name: 'Target change' });
    const phase = page.getByRole('timer', { name: 'Phase timer' }).getByTestId('timer-phase');

    // The camera has a scale for the new target: re-lock it, then confirm.
    await next();
    const relock = dialog.getByRole('group', { name: 'Re-lock scale' });
    await relock.getByRole('button', { name: 'Re-lock scale' }).click();
    await expect(relock).toContainText(/Locked scale (1\.99|2\.00)\d* px\/mm \(R_ref 29\.75 mm\)/, {
      timeout: 30_000,
    });
    // The error of a refused Accept stays while the dialog reads the step again.
    const accept = '**/api/v1/calibration/wizard/accept';
    await page.route(accept, (route) => route.fulfill({ status: 409, json: { error: 'no result yet' } }));
    await relock.getByRole('button', { name: 'Accept' }).click();
    const failed = dialog.getByText('The target change failed');
    await expect(failed).toBeVisible();
    await page.waitForResponse('**/api/v1/calibration/wizard');
    await page.waitForResponse('**/api/v1/calibration/wizard');
    await expect(failed).toBeVisible();
    await page.unroute(accept);
    await relock.getByRole('button', { name: 'Accept' }).click();
    await expect(relock.getByRole('status')).toContainText('Calibration version stored (wizard).');
    await dialog.getByRole('button', { name: 'Confirm' }).click();
    await expect(dialog).toHaveCount(0);
    await expect(phase).toHaveText('Second target');

    // No scale for the next target: Confirm is disabled. The dialog offers the
    // scale lock, and Skip continues with a warning.
    await next();
    await expect(dialog.getByRole('alert')).toContainText('The camera has no scale for this target.');
    await expect(relock.getByRole('button', { name: 'Lock scale', exact: true })).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Confirm' })).toBeDisabled();
    await dialog.getByRole('button', { name: 'Skip' }).click();
    await expect(dialog).toHaveCount(0);
    await expect(phase).toHaveText('Third target');
    page.on('dialog', (confirm) => void confirm.accept());
    await page.getByRole('button', { name: 'End session' }).click();
    const summary = page.getByRole('dialog', { name: 'End of session summary' });
    // The warning names the target as the New session dialog does (`/api/v1/targets`).
    await expect(summary.getByRole('list', { name: 'Session warnings' })).toHaveText(
      'Target change to 10 m Air Rifle without a scale',
    );
  } finally {
    await station.stop();
  }
});

// NFR-LAT-002 (docs/05): the browser measures the age of each aim sample on
// arrival with the ping/pong clock sync (FR-NET-005) and reports its p95 in
// `client.perf`. The test runs here, in the serial project, so no other
// test loads the machine.
test('NFR-LAT-002 the live view gets aim samples within 50 ms p95', async ({ page, request }) => {
  test.setTimeout(90_000);
  const station = await startStation(request, (folder) =>
    writeScenario(folder, light(readScenario('accuracy_ap10.json'))),
  );
  try {
    const created = await request.post(`${station.base}/api/v1/session`, {
      data: { title: 'Latency', target_id: 'issf_10m_air_pistol', input_mode: 'camera' },
    });
    expect(created.ok()).toBe(true);
    await page.goto(`${station.base}/`);
    let p95 = Number.NaN;
    await expect
      .poll(
        async () => {
          const doc = (await (await request.get(`${station.base}/api/v1/diagnostics`)).json()) as {
            stream: { hub: { clients: { perf?: { e2e_p95_ms?: number } }[] } };
          };
          const reported = doc.stream.hub.clients
            .map((client) => client.perf?.e2e_p95_ms)
            .find((value) => typeof value === 'number');
          if (reported !== undefined) p95 = reported;
          return reported !== undefined;
        },
        { timeout: 30_000 },
      )
      .toBe(true);
    test.info().annotations.push({ type: 'e2e_p95_ms', description: String(p95) });
    expect(p95).toBeGreaterThan(0);
    expect(p95).toBeLessThanOrEqual(50);
  } finally {
    await station.stop();
  }
});
