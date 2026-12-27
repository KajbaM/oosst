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
  'Scoring and display': 'display.score_mode',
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
  Sound: ['shot.gates.session', 'av_offset_us'],
  'Scoring and display': ['metrics.control_time_ms', 'trace.post_shot_ms'],
  Station: ['storage.compress', 'station.port'],
};

/** The groups without a basic setting: the simple mode has no tab for them. */
const HIDDEN_GROUPS: readonly string[] = ['Detection'];
const SIMPLE_GROUPS = SETTINGS_GROUP_NAMES.filter((group) => !HIDDEN_GROUPS.includes(group));

const modeSwitch = (page: Page) => page.getByRole('switch', { name: 'Advanced mode' });

test('FR-UI-008 default is simple', async ({ page }) => {
  await openSettingsView(page);
  await selectSettingsGroup(page, 'Calibration');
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
  const tabs = page.getByRole('tablist', { name: 'Settings groups' }).getByRole('tab');
  await expect(tabs).toHaveText([...SIMPLE_GROUPS]);
  for (const group of SIMPLE_GROUPS) {
    await showGroup(page, group);
    // Each group with a tab has content below its heading.
    await expect(page.locator('#settings-panel section:visible').first(), group).toBeVisible();
    // Each visible settings control has a basic setting.
    const advanced = (await visibleKeys(page)).filter((key) => LEVELS.get(key) !== 'basic');
    expect(advanced, group).toEqual([]);
  }
  // Camera: the controls show without their driver details.
  await selectSettingsGroup(page, 'Camera');
  await expect(page.locator('.control-kind')).toHaveCount(0);
  await expect(page.locator('.control-range')).toHaveCount(0);
  // A link to a group without a tab shows the group with the same tools: no
  // debug view and no detection method statistics.
  await page.goto('/#settings/detection');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Calibration');
  await expect(page.getByRole('button', { name: 'Find target' })).toBeVisible();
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

/**
 * The setting keys of each visible control in `scope`. A control can set
 * more than one key, for example the trace colour select.
 */
async function controlKeys(page: Page, scope: string): Promise<string[][]> {
  const values = await page
    .locator(`${scope} [data-setting-key]:visible`)
    .evaluateAll((controls) => controls.map((control) => control.getAttribute('data-setting-key') ?? ''));
  return values.map((value) => value.split(/\s+/).filter(Boolean));
}

/** The visible controls of `scope` that set no basic setting. */
async function advancedControls(page: Page, scope: string, LEVELS: Map<string, string>): Promise<string[]> {
  return (await controlKeys(page, scope))
    .filter((keys) => !keys.some((key) => LEVELS.get(key) === 'basic'))
    .map((keys) => keys.join(' '));
}

const TOOLS = ['reduced', 'lens', 'print'] as const;

async function openDisplayOptions(page: Page): Promise<void> {
  await page.goto('/');
  await page.locator('.display-options > summary').click();
  await expect(page.locator('.display-options-grid')).toBeVisible();
}

test('FR-UI-008 live display options and tools', async ({ page }) => {
  const LEVELS = await levels(page.request);
  // Live: the target toolbars and the Display options panel.
  await openDisplayOptions(page);
  const live = '.target-view';
  expect(await advancedControls(page, live, LEVELS)).toEqual([]);
  for (const key of ['display.show_shots', 'display.max_trace_s', 'display.shot_marker', 'display.zoom'])
    await expect(page.locator(`${live} [data-setting-key="${key}"]`).first(), key).toBeVisible();
  for (const key of ['display.trace_line_width_px', 'display.palette', 'display.ghost_previous'])
    await expect(page.locator(`${live} [data-setting-key="${key}"]`), key).toHaveCount(0);
  // Controls that set no setting stay: the MPI and Group toggles and the zoom buttons.
  await expect(page.getByRole('checkbox', { name: 'MPI' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Fit target' })).toBeVisible();
  await expect(page.getByTestId('advanced-changed')).toHaveCount(0);

  // Tools: each tool shows only basic settings and stays usable.
  await page.getByRole('tab', { name: 'Tools', exact: true }).click();
  for (const tool of TOOLS) {
    await page.locator(`a[href="#tools/${tool}"]`).click();
    const panel = `[data-tool="${tool}"]`;
    await expect(page.locator(panel)).toBeVisible();
    expect(await advancedControls(page, panel, LEVELS), tool).toEqual([]);
  }
  await expect(page.locator('[data-setting-key="tools.eye_offset_m"]')).toHaveCount(0);
  await expect(page.locator('[data-setting-key="tools.print.style"]')).toHaveCount(0);
  await expect(page.locator('[data-setting-key="tools.print.paper"]')).toBeVisible();
  await expect(page.locator('#tool-print-paper option[value="custom"]')).toHaveCount(0);
  // Print with the basic options only: the scale comes from the stored distance.
  await expect(page.locator('[data-tool="print"] [data-output="k"]')).toHaveText(/^0\.\d{4}$/);
  await expect(page.getByRole('button', { name: 'Download PDF' })).toBeVisible();

  // The mode switch of the Tools page turns on the advanced mode.
  await modeSwitch(page).check();
  expect(await storedMode(page)).toBe('advanced');
  for (const key of ['tools.print.style', 'tools.print.scale_source', 'tools.print.ruler_measured_mm'])
    await expect(page.locator(`[data-setting-key="${key}"]`), key).toBeVisible();
  await page.locator('a[href="#tools/lens"]').click();
  for (const key of ['tools.eye_offset_m', 'tools.lens.pixel_pitch_um', 'tools.lens.black_px'])
    await expect(page.locator(`[data-setting-key="${key}"]`), key).toBeVisible();

  // The Live display options show all their settings again.
  await openDisplayOptions(page);
  for (const key of [
    'display.trace_line_width_px',
    'display.palette',
    'display.ghost_previous',
    'display.paper_color',
    'live.auto_replay.pause_ms',
  ])
    await expect(page.locator(`${live} [data-setting-key="${key}"]`).first(), key).toBeVisible();
  // The switch of the Display options panel turns on the simple mode again.
  await page.locator('.display-options-grid').getByRole('switch', { name: 'Advanced mode' }).uncheck();
  expect(await storedMode(page)).toBe('simple');
  await expect(page.locator(`${live} [data-setting-key="display.palette"]`)).toHaveCount(0);
});

test('FR-UI-008 hidden live and tool settings still apply and count', async ({ page }) => {
  await page.goto('/');
  // The ghost trace is off and the eye offset is 1 m: two hidden settings.
  await page.evaluate(() => {
    localStorage.setItem('oosst.v1.view.live.ghost', 'false');
    localStorage.setItem('oosst.v1.view.tools.discipline', '10m_air_pistol');
    localStorage.setItem('oosst.v1.view.tools.practice_distance_m', '5');
    localStorage.setItem('oosst.v1.view.tools.eye_offset_m', '1');
  });
  try {
    await openDisplayOptions(page);
    const notice = page.locator('.display-options-grid').getByTestId('advanced-changed');
    await expect(notice).toContainText('Advanced settings changed: 1');
    await page.getByRole('tab', { name: 'Tools', exact: true }).click();
    await page.locator('a[href="#tools/reduced"]').click();
    await expect(page.getByTestId('advanced-changed')).toContainText('Advanced settings changed: 1');
    // k = (5 + 1) / (10 + 1): the hidden eye offset applies (0.7 m gives 0.5327).
    await expect(page.locator('[data-tool="reduced"] [data-output="k"]')).toHaveText('0.5455');
    await page
      .getByTestId('advanced-changed')
      .getByRole('button', { name: 'Show advanced settings' })
      .click();
    expect(await storedMode(page)).toBe('advanced');
    await expect(page.locator('[data-setting-key="tools.eye_offset_m"]')).toHaveValue('1');
  } finally {
    await page.evaluate(() => {
      for (const key of ['live.ghost', 'tools.discipline', 'tools.practice_distance_m', 'tools.eye_offset_m'])
        localStorage.removeItem(`oosst.v1.view.${key}`);
    });
  }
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
    // The Detection group has no tab in the simple mode, so each group
    // counts its changed settings (A10).
    const notice = page.getByTestId('advanced-changed');
    await expect(notice).toContainText('Advanced settings changed: 1');
    await selectSettingsGroup(page, 'Calibration');
    await expect(notice).toContainText('Advanced settings changed: 1');
    // The hidden setting still applies: the station keeps the stored value.
    const effective = (await (await page.request.get('/api/v1/settings/app')).json()) as {
      settings: { kf: { q: number } };
    };
    expect(effective.settings.kf.q).toBe(changed);
    // The link turns on the advanced mode, and the field shows the value.
    await notice.getByRole('button', { name: 'Show advanced settings' }).click();
    expect(await storedMode(page)).toBe('advanced');
    await expect(notice).toHaveCount(0);
    await selectSettingsGroup(page, 'Detection');
    const details = page.locator('details.settings-advanced');
    await details.locator('summary').click();
    await expect(page.locator('[data-setting-key="kf.q"]')).toHaveValue(String(changed));
  } finally {
    await page.request.patch('/api/v1/settings/app', { data: { kf: { q: null } } });
  }
});
