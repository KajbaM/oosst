import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { selectSettingsGroup, SETTINGS_GROUP_NAMES } from './settingsNav';
import { UI_MODE_KEY } from './uiModeState';

/**
 * FR-UI-008 (change `ui-simple-advanced`, docs/13 §1): the simple and the
 * advanced mode of this browser. The shared Playwright configuration
 * starts each browser in the advanced mode (`e2e/uiModeState.ts`); these
 * tests start with an empty storage, so they see the default.
 *
 * The test of the count changes `kf.q` of the shared station and resets it.
 * It runs in its own project, after all other tests (playwright.config.ts).
 */
test.use({ storageState: { cookies: [], origins: [] } });
test.describe.configure({ mode: 'serial' });

interface Node {
  $ref?: string;
  properties?: Record<string, Node>;
  'x-leaf'?: boolean;
  'x-oosst-level'?: string;
}
type Root = Node & { $defs: Record<string, Node> };

/** The level of each leaf key of the served settings schema. */
async function levels(request: APIRequestContext): Promise<Map<string, string>> {
  const root = (await (await request.get('/api/v1/settings/schema')).json()) as Root;
  const resolve = (node: Node): Node =>
    node.$ref ? resolve(root.$defs[node.$ref.replace('#/$defs/', '')]) : node;
  const out = new Map<string, string>();
  const walk = (node: Node, prefix: string) => {
    const resolved = resolve(node);
    if (resolved.properties && (node['x-leaf'] ?? resolved['x-leaf']) !== true) {
      for (const [name, child] of Object.entries(resolved.properties))
        walk(child, prefix ? `${prefix}.${name}` : name);
    } else out.set(prefix, node['x-oosst-level'] ?? '');
  };
  walk(root, '');
  return out;
}

/** The keys of the visible settings controls of the page. */
async function visibleKeys(page: Page): Promise<string[]> {
  const keys = await page
    .locator('[data-setting-key]:visible')
    .evaluateAll((controls) => controls.map((control) => control.getAttribute('data-setting-key') ?? ''));
  return [...new Set(keys.flatMap((value) => value.split(/\s+/).filter(Boolean)))].sort();
}

async function storedMode(page: Page): Promise<string | null> {
  return page.evaluate((key) => localStorage.getItem(key), UI_MODE_KEY);
}

async function openSettingsView(page: Page): Promise<void> {
  await page.goto('/');
  await page.getByRole('tab', { name: 'Settings', exact: true }).click();
}

/**
 * A basic control that shows when the group has loaded its settings. A
 * group without one waits for its requests to end.
 */
const READY: Partial<Record<(typeof SETTINGS_GROUP_NAMES)[number], string>> = {
  Calibration: 'orientation.rotate',
  Sound: 'audio.device_id',
  Station: 'station.lane_number',
};

/** Selects a group and waits until its forms have loaded. */
async function showGroup(page: Page, group: (typeof SETTINGS_GROUP_NAMES)[number]): Promise<void> {
  await selectSettingsGroup(page, group);
  const ready = READY[group];
  if (ready) await expect(page.locator(`[data-setting-key="${ready}"]`).first()).toBeVisible();
  else await page.waitForLoadState('networkidle');
}

/** Advanced settings that each group shows in the advanced mode. */
const ADVANCED: Partial<Record<(typeof SETTINGS_GROUP_NAMES)[number], string[]>> = {
  Detection: ['kf.q', 'd2.rays', 'd3.max_peaks', 'detector.fusion'],
  Sound: ['shot.gates.air.G1', 'audio.refractory_ms'],
  'Scoring and display': ['metrics.control_time_ms', 'trace.post_shot_ms'],
  Station: ['storage.compress', 'station.port'],
};

const modeSwitch = (page: Page) => page.getByRole('switch', { name: 'Advanced mode' });

test('FR-UI-008 default is simple', async ({ page }) => {
  await openSettingsView(page);
  await selectSettingsGroup(page, 'Detection');
  expect(await storedMode(page)).toBeNull();
  await expect(modeSwitch(page)).not.toBeChecked();
  // The basic settings of the group show: the scale lock and the zero.
  await expect(page.getByRole('button', { name: 'Lock scale' })).toBeVisible();
  // No Kalman, D2 or D3 parameter.
  const keys = await visibleKeys(page);
  expect(keys.filter((key) => /^(kf|d2|d3)\./.test(key))).toEqual([]);
  await expect(page.locator('[data-setting-key="kf.q"]')).toHaveCount(0);
  // The mode switch, on and off again.
  await modeSwitch(page).check();
  expect(await storedMode(page)).toBe('advanced');
  await modeSwitch(page).uncheck();
  expect(await storedMode(page)).toBe('simple');
});

test('FR-UI-008 hidden parts in the simple mode', async ({ page }) => {
  const LEVELS = await levels(page.request);
  expect(LEVELS.get('kf.q')).toBe('advanced');
  expect(LEVELS.get('camera.fps')).toBe('basic');
  await openSettingsView(page);
  for (const group of SETTINGS_GROUP_NAMES) {
    await showGroup(page, group);
    // Each visible settings control has a basic setting.
    const advanced = (await visibleKeys(page)).filter((key) => LEVELS.get(key) !== 'basic');
    expect(advanced, group).toEqual([]);
  }
  // Camera: the controls show without their driver details.
  await selectSettingsGroup(page, 'Camera');
  await expect(page.locator('.control-kind')).toHaveCount(0);
  await expect(page.locator('.control-range')).toHaveCount(0);
  // Detection: no debug view and no detection method statistics.
  await selectSettingsGroup(page, 'Detection');
  await expect(page.locator('#detection-debug-view')).toBeHidden();
  await expect(page.getByRole('status', { name: 'Detection cost' })).toHaveCount(0);
  await expect(page.getByRole('region', { name: 'Detection methods' })).toHaveCount(0);
  // Diagnostics: the status overview without the technical cards.
  await page.getByRole('tab', { name: 'Diagnostics', exact: true }).click();
  await expect(page.getByRole('region', { name: 'Station diagnostics' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Camera diagnostics' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Browser diagnostics' })).toHaveCount(0);
  await expect(page.getByRole('region', { name: 'Simulator controls' })).toHaveCount(0);
});

test('FR-UI-008 advanced mode shows everything', async ({ page }) => {
  await openSettingsView(page);
  await modeSwitch(page).check();
  await page.reload();
  expect(await storedMode(page)).toBe('advanced');
  await expect(modeSwitch(page)).toBeChecked();
  for (const group of SETTINGS_GROUP_NAMES) {
    await showGroup(page, group);
    if (group === 'Detection') {
      const details = page.locator('details.settings-advanced');
      await details.locator('summary').click();
      await expect(details).toHaveAttribute('open', '');
      await expect(page.locator('#detection-debug-view')).toBeVisible();
      await expect(page.getByRole('status', { name: 'Detection cost' })).toBeVisible();
    }
    // Advanced settings of each kind have a control again.
    for (const key of ADVANCED[group] ?? [])
      await expect(page.locator(`[data-setting-key="${key}"]`).first(), key).toBeVisible();
  }
  await page.getByRole('tab', { name: 'Diagnostics', exact: true }).click();
  await expect(page.getByRole('region', { name: 'Browser diagnostics' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Live stream diagnostics' })).toBeVisible();
});

test('FR-UI-008 hidden changed settings are visible as a count', async ({ page }) => {
  const original = (
    (await (await page.request.get('/api/v1/settings/app')).json()) as { settings: { kf: { q: number } } }
  ).settings.kf.q;
  const changed = original === 1234 ? 1235 : 1234;
  const patched = await page.request.patch('/api/v1/settings/app', { data: { kf: { q: changed } } });
  expect(patched.ok()).toBe(true);
  try {
    await openSettingsView(page);
    await selectSettingsGroup(page, 'Detection');
    const notice = page.getByTestId('advanced-changed');
    await expect(notice).toContainText('Advanced settings changed: 1');
    // Another group has no hidden changed setting: it shows nothing.
    await selectSettingsGroup(page, 'Calibration');
    await expect(notice).toHaveCount(0);
    await selectSettingsGroup(page, 'Detection');
    // The hidden setting still applies: the station keeps the stored value.
    const effective = (await (await page.request.get('/api/v1/settings/app')).json()) as {
      settings: { kf: { q: number } };
    };
    expect(effective.settings.kf.q).toBe(changed);
    // The link turns on the advanced mode, and the field shows the value.
    await notice.getByRole('button', { name: 'Show advanced settings' }).click();
    expect(await storedMode(page)).toBe('advanced');
    await expect(notice).toHaveCount(0);
    const details = page.locator('details.settings-advanced');
    await details.locator('summary').click();
    await expect(page.locator('[data-setting-key="kf.q"]')).toHaveValue(String(changed));
  } finally {
    await page.request.patch('/api/v1/settings/app', { data: { kf: { q: null } } });
  }
});
