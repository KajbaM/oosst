import { expect, test, type Locator, type Page } from '@playwright/test';
import { openAdvanced, openSettings, selectSettingsGroup, type SettingsGroupName } from './settingsNav';

/**
 * E2E-07, docs/19 §6 (2): each field of the generic settings forms changes
 * the effective value. The test changes every number, checkbox and select
 * field of each form through the UI (each valid value applies when its
 * field loses the focus, a select or a checkbox at once), reads
 * `GET /api/v1/settings/app`, and then resets the form to the defaults, so
 * the shared station keeps its settings.
 */

type Change = { key: string; expected: unknown };

const valueAt = (settings: unknown, key: string): unknown =>
  key
    .split('.')
    .reduce<unknown>((node, part) => (node as Record<string, unknown> | undefined)?.[part], settings);

async function changeFields(form: Locator): Promise<Change[]> {
  const changes: Change[] = [];
  for (const field of await form.locator('[data-setting-key]').all()) {
    const key = (await field.getAttribute('data-setting-key')) ?? '';
    if (!(await field.isEnabled())) continue;
    const tag = await field.evaluate((element) => element.tagName.toLowerCase());
    const type = (await field.getAttribute('type')) ?? '';
    if (tag === 'input' && type === 'checkbox') {
      const checked = await field.isChecked();
      await field.setChecked(!checked);
      changes.push({ key, expected: !checked });
    } else if (tag === 'input' && type === 'number') {
      const [min, max, current] = [
        await field.getAttribute('min'),
        await field.getAttribute('max'),
        await field.inputValue(),
      ];
      if (min === null || max === null || min === max) continue;
      const next = Number(current) === Number(min) ? max : min;
      await field.fill(next);
      await field.blur();
      changes.push({ key, expected: Number(next) });
    } else if (tag === 'select') {
      const current = await field.inputValue();
      const options = await field
        .locator('option')
        .evaluateAll((items) => items.map((item) => (item as HTMLOptionElement).value));
      const next = options.find((option) => option !== current && option !== '');
      if (next === undefined) continue;
      await field.selectOption(next);
      changes.push({ key, expected: next });
    }
  }
  return changes;
}

async function settings(page: Page): Promise<unknown> {
  return ((await (await page.request.get('/api/v1/settings/app')).json()) as { settings: unknown }).settings;
}

/** The generic forms of each Settings group: 12 forms, one for each form group of `settingFields.ts`. */
const FORMS_PER_GROUP: [SettingsGroupName, number][] = [
  ['Detection', 2],
  ['Calibration', 1],
  ['Sound', 1],
  ['Scoring and display', 3],
  ['Library', 1],
  ['Station', 4],
];

// The defaults include the sighters at the start of free training. The test
// stations have them off (`appSettings.ts`), and later tests of this station
// count practice shots.
test.afterAll(async ({ request }) => {
  const restored = await request.patch('/api/v1/settings/app', {
    data: { session: { start_with_sighters: false } },
  });
  expect(restored.ok(), await restored.text()).toBe(true);
});

test('E2E-07 each generic settings form field changes the effective value', async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.goto('/');
  await page.getByRole('tab', { name: 'Settings' }).click();
  const forms = page.locator('form.settings-form');
  const checked: string[] = [];
  // FR-SET-013: the view shows one group at a time. The generic forms of each group.
  for (const [group, expected] of FORMS_PER_GROUP) {
    await selectSettingsGroup(page, group);
    if (group === 'Detection') await openAdvanced(page);
    // The forms render in steps after the settings load; wait for all of them.
    await expect.poll(() => forms.count(), group).toBe(expected);
    for (let index = 0; index < expected; index += 1) {
      const form = forms.nth(index);
      const changes = await changeFields(form);
      if (changes.length === 0) continue;
      await expect(form.getByRole('status')).toBeVisible();
      for (const change of changes) {
        // A select holds text; a numeric enum value compares as text.
        await expect
          .poll(async () => String(valueAt(await settings(page), change.key)), { message: change.key })
          .toBe(String(change.expected));
        checked.push(change.key);
      }
      await form.getByRole('button', { name: 'Reset to defaults' }).click();
      await expect(form.getByRole('status')).toBeVisible();
    }
  }
  // The forms cover many keys; the list shows which.
  expect(checked.length).toBeGreaterThan(20);
});

test('FR-SET-006 release quality weights are one object setting with a field per weight', async ({
  page,
}) => {
  await page.goto('/');
  await openSettings(page, 'Scoring and display');
  const form = page.getByRole('form', { name: 'Metrics' });
  const weights = form.locator('[data-setting-key="metrics.release_quality_weights"]');
  await expect(weights.getByRole('spinbutton')).toHaveCount(9);
  const speed = weights.getByLabel('Speed weight (default 6)');
  await speed.fill('3');
  await speed.blur();
  await expect(form.getByRole('status')).toBeVisible();
  await expect
    .poll(
      async () =>
        ((await settings(page)) as { metrics: { release_quality_weights: Record<string, number> } }).metrics
          .release_quality_weights,
    )
    .toMatchObject({ v: 3, v_cap: 30, inward: 5 });
  await form.getByRole('button', { name: 'Reset to defaults' }).click();
  await expect(form.getByRole('status')).toBeVisible();
  const reset = (await settings(page)) as { metrics: { release_quality_weights: Record<string, number> } };
  expect(reset.metrics.release_quality_weights.v).toBe(6);
});
