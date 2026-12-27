/// <reference types="node" />
import { randomUUID } from 'node:crypto';
import { copyFileSync, existsSync } from 'node:fs';
import { availableParallelism, homedir, tmpdir } from 'node:os';
import { join } from 'node:path';
import { defineConfig, devices, type PlaywrightTestProject } from '@playwright/test';
import { practiceAppSettings } from './e2e/appSettings';
import { advancedModeState } from './e2e/uiModeState';

// No test station shows a status tray icon (NFR-INST-002). The stations
// that the specs start get this value from process.env.
process.env.OOSST_NO_TRAY = '1';
const fixtureId = randomUUID();
// OOSST_E2E_PORT lets several checkouts run the suite at the same time.
const firstPort = Number(process.env.OOSST_E2E_PORT ?? '18080');
// Each Playwright worker has its own station: the session, the settings and
// the equipment of a test then do not change a test that runs at the same
// time. Half of the processors, as the default of Playwright, but at most 6.
const workers = Math.min(6, Math.max(1, Math.floor(availableParallelism() / 2)));
const stationPorts = Array.from({ length: workers }, (_, index) => firstPort + index);
// Playwright reads this file again in each worker, with the number of the
// worker in TEST_PARALLEL_INDEX. More workers (`--workers`) share stations.
const port = stationPorts[Number(process.env.TEST_PARALLEL_INDEX ?? 0) % workers];
// OOSST_E2E_CHANNEL selects an installed browser, for example `msedge`
// (NFR-PORT-002; the Windows CI job). Without it, the tests use the
// Chromium of Playwright.
const channel = process.env.OOSST_E2E_CHANNEL || undefined;
// OOSST_E2E_STATION is the path of a built station. CI builds the station
// one time and gives it to each e2e job. Without it, cargo builds it here.
const station = process.env.OOSST_E2E_STATION
  ? `"${process.env.OOSST_E2E_STATION}"`
  : 'cargo run --manifest-path ../Cargo.toml -p oosst-station --';
const baseURL = `http://127.0.0.1:${port}`;
// OOSST_E2E_BROWSERS selects other browser engines, for example
// `firefox,webkit` (NFR-PORT-002). With it, the run has one project per
// engine, and each project runs only the live and replay viewing tests
// (tag `@viewing`). Without it, the run has the Chromium projects below.
const viewingDevices = { firefox: devices['Desktop Firefox'], webkit: devices['Desktop Safari'] } as const;
type ViewingBrowser = keyof typeof viewingDevices;
const viewingBrowsers = (process.env.OOSST_E2E_BROWSERS ?? '')
  .split(',')
  .map((name) => name.trim())
  .filter((name) => name !== '')
  .map((name) => {
    if (!(name in viewingDevices)) throw new Error(`OOSST_E2E_BROWSERS: unknown browser "${name}"`);
    return name as ViewingBrowser;
  });
// The projects run one after the other. Some viewing tests start their own
// station on a fixed port, so two engines cannot run them at the same time.
const viewingProjects =
  viewingBrowsers.length === 0
    ? undefined
    : viewingBrowsers.map((name, index) => ({
        name: `${name}-viewing`,
        grep: /@viewing/,
        dependencies: index > 0 ? [`${viewingBrowsers[index - 1]}-viewing`] : [],
        use: { ...viewingDevices[name], channel: undefined },
      }));
// The tests of one worker share its station. The equipment test changes the current
// equipment profile, which holds equipment-scoped settings that other
// tests read. It runs only after all other tests are complete.
// The presets test opens the New session dialog. A session of a parallel
// test can hide the New session button or open the end summary, so it
// runs with the equipment test, after the shared-station tests. The
// session metadata test creates and ends sessions. When it ran in
// parallel with the presets test, the end summary of its session covered
// the New session button of the presets test (CI, 2026-12-03). So it runs
// alone, after the equipment-switch tests.
// The wizard tests start their own simulator stations. Their shots pass
// the aiming gate only when the simulated camera gets enough CPU time, so
// they run last, one test at a time, when no other test runs.
// The mode tests (timer bar, elimination markers, conformity) run timed
// sessions and read the live view. A session of a parallel test replaces
// their session, so they run alone, after the session metadata test.
// E2E-11 starts its own station with LAN access on. It runs after the
// wizard tests, so its station does not take CPU time from them.
// E2E-14, the sound event log test, the calibration panel test and the
// sensor test start their own simulator station with a camera session. Its shots pass the
// aiming gate only with enough CPU time, so they run last, one file at a
// time, when no other test runs.
// The FR-UI-008 mode test changes `kf.q` of the shared station and resets
// it, so it runs last, when no other test runs.
// E2E-07 changes and resets every generic setting of the shared station.
// A parallel test that reads or writes the settings would see its values,
// so it runs alone, after the shared-station tests. The preview limit test
// starts its own station with a 640 × 480 simulated camera. Its CPU load
// can make the smooth zoom of a parallel test skip its steps, so it runs
// in that project too.
// A test with the tag `@alone` measures a rate in the page. Parallel tests
// take CPU time from the page and make the rate too low, so it runs alone.
const chromiumProjects: PlaywrightTestProject[] = [
  {
    name: 'shared-station',
    grepInvert: /@alone/,
    testIgnore:
      /(settingsEffect|previewLimits|lensProfile|equipment|presets|sessionMeta|modes|wizard|lanPairing|soundLog|calibrationPanel|sensors|uiMode)\.spec\.ts/,
  },
  {
    name: 'settings-effect',
    testMatch: /(settingsEffect|previewLimits|lensProfile)\.spec\.ts/,
    dependencies: ['shared-station'],
  },
  {
    name: 'equipment-switch',
    testMatch: /(equipment|presets)\.spec\.ts/,
    dependencies: ['settings-effect'],
  },
  { name: 'session-meta', testMatch: /sessionMeta\.spec\.ts/, dependencies: ['equipment-switch'] },
  // The signal test needs Web Audio without a user gesture (ADR-015).
  {
    name: 'session-modes',
    testMatch: /modes\.spec\.ts/,
    dependencies: ['session-meta'],
    use: { launchOptions: { args: ['--autoplay-policy=no-user-gesture-required'] } },
  },
  { name: 'calibration-wizard', testMatch: /wizard\.spec\.ts/, dependencies: ['session-modes'] },
  { name: 'lan-pairing', testMatch: /lanPairing\.spec\.ts/, dependencies: ['calibration-wizard'] },
  { name: 'sound-log', testMatch: /soundLog\.spec\.ts/, dependencies: ['lan-pairing'] },
  { name: 'calibration-panel', testMatch: /calibrationPanel\.spec\.ts/, dependencies: ['sound-log'] },
  { name: 'sensors', testMatch: /sensors\.spec\.ts/, dependencies: ['calibration-panel'] },
  { name: 'ui-mode', testMatch: /uiMode\.spec\.ts/, dependencies: ['sensors'] },
  { name: 'rate-alone', testMatch: /audio\.spec\.ts/, grep: /@alone/, dependencies: ['ui-mode'] },
];
// OOSST_E2E_PART runs one part of the suite, so that CI can run the parts
// at the same time, each with its own station: `shared` is the first
// project, whose tests run in parallel workers, and `alone` is each other
// project. The two parts together are always the full suite.
const [sharedProject, ...aloneProjects] = chromiumProjects;
const part = process.env.OOSST_E2E_PART || undefined;
if (part !== undefined && part !== 'shared' && part !== 'alone')
  throw new Error(`OOSST_E2E_PART: unknown part "${part}"`);
const partProjects = {
  shared: [sharedProject],
  alone: aloneProjects.map((project) => ({
    ...project,
    dependencies: project.dependencies?.filter((name) => name !== sharedProject.name),
  })),
};

const userSettings =
  process.env.OOSST_SETTINGS_PATH ??
  join(process.env.XDG_CONFIG_HOME ?? join(homedir(), '.config'), 'oosst', 'station-settings.v1.json');

/** The station of one worker, with its own settings and its own library. */
function stationServer(port: number) {
  const files = `oosst-e2e-${fixtureId}-${port}`;
  const settings = join(tmpdir(), `${files}.json`);
  if (existsSync(userSettings)) copyFileSync(userSettings, settings);
  return {
    command: `${station} --no-open`,
    url: `http://127.0.0.1:${port}/api/v1/info`,
    env: {
      OOSST_PORT: String(port),
      OOSST_NO_TRAY: '1',
      OOSST_SETTINGS_PATH: settings,
      // A folder of its own: backups go to `backups/` next to the library (FR-SET-009).
      OOSST_HISTORY_PATH: join(tmpdir(), files, 'oosst.db'),
      OOSST_APP_SETTINGS_PATH: practiceAppSettings(join(tmpdir(), `${files}-app.json`)),
    },
    reuseExistingServer: false,
    timeout: 120_000,
  };
}

export default defineConfig({
  testDir: './e2e',
  // CI runs a failed test once more (project owner, 2026-12-03). A test
  // that passes on the retry is reported as "flaky", so it stays visible
  // and gets an entry in openspec/GAPS.md. Local runs do not retry.
  retries: process.env.CI ? 1 : 0,
  // The `github` reporter adds the failed and the flaky tests to the
  // summary of the workflow run.
  reporter: process.env.CI ? [['list'], ['github']] : 'list',
  // Each browser starts in the advanced mode of FR-UI-008, so each test
  // finds the advanced settings. `uiMode.spec.ts` tests the default.
  use: { ...devices['Desktop Chrome'], channel, baseURL, storageState: advancedModeState(port, firstPort) },
  projects: viewingProjects ?? (part ? partProjects[part] : chromiumProjects),
  workers,
  // Only the main process starts the stations.
  webServer: process.env.TEST_PARALLEL_INDEX === undefined ? stationPorts.map(stationServer) : undefined,
});
