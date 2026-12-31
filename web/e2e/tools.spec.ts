import { expect, test, type Page } from '@playwright/test';

/**
 * The Tools view (FR-TOOL-002, FR-TOOL-003, FR-TOOL-004, docs/13 §9). The
 * tools send no station command, so every role sees the tab. A viewer page
 * uses a mocked stream with the viewer welcome, as in `role.spec.ts`.
 */
const snapshot = {
  session_id: 'tools-fixture',
  status: 'idle',
  title: 'Tools fixture',
  target_id: 'issf_10m_air_pistol',
  input_mode: 'simulator',
  elapsed_us: 0,
  shots: [],
  actions: { undo: false },
};

async function mockViewer(page: Page) {
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: snapshot }));
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    socket.onMessage((message) => {
      const hello = JSON.parse(String(message)) as { type: string };
      if (hello.type !== 'hello') return;
      socket.send(
        JSON.stringify({
          type: 'welcome',
          data: {
            epoch: 'tools-e2e',
            channels: {},
            role: 'viewer',
            permissions: [],
            station: { id: null, name: 'Lane T' },
          },
        }),
      );
      socket.send(JSON.stringify({ type: 'state', data: snapshot }));
    });
  });
}

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await page.goto('about:blank');
});

/** A browser with English texts drops the comma: `4,5` gave 45. */
test('nfr_usa_011: a number field takes a decimal comma', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('tab', { name: 'Tools' }).click();
  const field = page.getByLabel('Practice distance (m)').first();
  for (const [text, value] of [
    ['4,5', '4.5'],
    ['4.5', '4.5'],
    ['-1,25', '-1.25'],
    ['12', '12'],
  ]) {
    await field.fill('');
    await field.pressSequentially(text);
    await expect(field, text).toHaveValue(value);
  }
  // The keyboard of a phone and a paste give more than one character.
  await field.fill('');
  await page.keyboard.insertText('7,25');
  await expect(field).toHaveValue('7.25');
  await field.press('ControlOrMeta+a');
  await field.press('ControlOrMeta+c');
  await field.fill('');
  await field.press('ControlOrMeta+v');
  await expect(field).toHaveValue('7.25');
});

/** Chromium changed the value of the field and did not scroll. */
test('nfr_usa_012: the wheel does not change a number field', async ({ page }) => {
  await page.setViewportSize({ width: 820, height: 420 });
  await page.goto('/');
  await page.getByRole('tab', { name: 'Tools' }).click();
  const field = page.getByLabel('Practice distance (m)').first();
  await field.fill('5');
  await field.hover();
  const top = async () => (await field.boundingBox())?.y ?? 0;
  const start = await top();
  await page.mouse.wheel(0, 60);
  await expect.poll(top).toBeLessThan(start);
  await expect(field).toHaveValue('5');
});

test('FR-TOOL-002 FR-TOOL-003 FR-TOOL-004 tools tab calculators', async ({ page }) => {
  await page.goto('/');
  await page.evaluate(() => {
    for (const key of Object.keys(localStorage))
      if (key.startsWith('oosst.v1.view.tools.')) localStorage.removeItem(key);
  });
  await page.goto('/');
  const tabs = page.getByRole('tablist', { name: 'Station views' });
  // `allTextContents` does not wait, so wait for the tab first.
  await expect(tabs.getByRole('tab', { name: 'Tools' })).toBeVisible();
  const names = await tabs.getByRole('tab').allTextContents();
  expect(names.map((name) => name.trim()).indexOf('Tools')).toBe(
    names.map((name) => name.trim()).indexOf('History') + 1,
  );
  await tabs.getByRole('tab', { name: 'Tools' }).click();
  await expect(page).toHaveURL(/#tools\/reduced$/);

  // Reduced distance: 10 m Air Pistol at 5.0 m, e = 0.7 m, h_eye = 1.60 m.
  const reduced = page.getByRole('region', { name: 'Reduced distance' });
  await reduced.getByLabel('Discipline').selectOption('10m_air_pistol');
  await reduced.getByLabel('Practice distance (m)').fill('5');
  await reduced.getByLabel('Eye offset (m)').fill('0.7');
  await reduced.getByLabel('Eye height (m)').fill('1.6');
  await expect(reduced.locator('[data-output="k"]')).toHaveText('0.5327');
  await expect(reduced.locator('[data-output="black"]')).toContainText('31.7');
  await expect(reduced.locator('[data-output="height"]')).toContainText('1.493');
  await expect(reduced.locator('[data-output="angle"]')).toContainText('−1.07');

  // 50 m Rifle Prone at 10 m with h_eye = 0.30 m.
  await reduced.getByLabel('Discipline').selectOption('50m_rifle_prone');
  await reduced.getByLabel('Practice distance (m)').fill('10');
  await reduced.getByLabel('Eye height (m)').fill('0.3');
  await expect(reduced.locator('[data-output="k"]')).toHaveText('0.2110');
  await expect(reduced.locator('[data-output="height"]')).toContainText('0.395');

  // A distance longer than D_nom gives a field message and no result.
  await reduced.getByLabel('Discipline').selectOption('10m_air_pistol');
  await reduced.getByLabel('Practice distance (m)').fill('12');
  await expect(reduced.locator('[data-field-error="tools.practice_distance_m"]')).toBeVisible();
  await expect(reduced.locator('[data-output="k"]')).toHaveCount(0);
  await reduced.getByLabel('Practice distance (m)').fill('5');

  // Lens: 100 px black gives f = 47.3 mm.
  await page.getByRole('link', { name: 'Lens / FOV' }).click();
  await expect(page).toHaveURL(/#tools\/lens$/);
  const lens = page.getByRole('region', { name: 'Lens / FOV' });
  await lens.getByLabel('Pixel pitch (µm)').fill('3');
  await lens.getByLabel('Image width (px)').fill('640');
  await lens.getByLabel('Black diameter (px)').fill('100');
  await expect(lens.locator('[data-output="focal"]')).toContainText('47.3');
  await expect(lens.locator('[data-output="fov"]')).toContainText('381');

  // FR-TOOL-006: a row of the comparison sets the focal length.
  await lens.getByRole('button', { name: 'Use 50 mm', exact: true }).click();
  await expect(lens.locator('[data-output="black_px"]')).toContainText('105.7');
  await lens.getByRole('radio', { name: 'Black diameter in px' }).check();
  await expect(lens.locator('tr[data-verdict="best"]')).toHaveCount(1);

  // On a phone, the table scrolls in its box and the page keeps its width.
  const size = page.viewportSize();
  await page.setViewportSize({ width: 390, height: 844 });
  await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
  if (size) await page.setViewportSize(size);

  // FR-TOOL-008: a group left and high moves right and down.
  await page.getByRole('link', { name: 'Sight adjustment' }).click();
  const sight = page.getByRole('region', { name: 'Sight adjustment' });
  await sight.getByLabel('One click moves the impact by (mm)').fill('1.5');
  // The decimal keypad of an iPhone has no minus key.
  for (const name of ['Group centre, right is + (mm)', 'Group centre, up is + (mm)'])
    await expect(sight.getByLabel(name)).not.toHaveAttribute('inputmode');
  await sight.getByLabel('Group centre, right is + (mm)').fill('-8');
  await sight.getByLabel('Group centre, up is + (mm)').fill('5');
  await expect(sight.locator('[data-output="clicks_x"]')).toHaveText('5 clicks to the right');
  await expect(sight.locator('[data-output="clicks_y"]')).toHaveText('3 clicks down');

  // FR-TOOL-007: a card with a black of 31.7 mm belongs to 5 m.
  await page.getByRole('link', { name: 'Reduced distance' }).click();
  await reduced.getByLabel('Measured black diameter (mm)').fill('31.7');
  await expect(reduced.locator('[data-output="card_distance"]')).toContainText('5.00 m');
  await page.getByRole('link', { name: 'Lens / FOV' }).click();

  // The values stay after a reload.
  await page.reload();
  await expect(page.getByRole('region', { name: 'Lens / FOV' })).toBeVisible();
  await page.getByRole('link', { name: 'Reduced distance' }).click();
  await expect(
    page.getByRole('region', { name: 'Reduced distance' }).getByLabel('Practice distance (m)'),
  ).toHaveValue('5');

  // A viewer sees the Tools tab and the calculators.
  // A `#tools/<id>` link elsewhere, as in the scale-lock step, opens the tool.
  await tabs.getByRole('tab', { name: 'History' }).click();
  await expect(page).not.toHaveURL(/#tools/);
  await page.evaluate(() => {
    window.location.hash = '#tools/lens';
  });
  await expect(tabs.getByRole('tab', { name: 'Tools' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('region', { name: 'Lens / FOV' })).toBeVisible();

  // A fragment-only navigation does not reload the page, so leave it first.
  await page.goto('about:blank');
  await mockViewer(page);
  await page.goto('/#tools/reduced');
  await expect(page.getByLabel('Role', { exact: true })).toHaveText('VIEWER');
  await expect(page.getByRole('tab', { name: 'Tools' })).toHaveAttribute('aria-selected', 'true');
  await expect(
    page.getByRole('region', { name: 'Reduced distance' }).locator('[data-output="k"]'),
  ).toHaveText('0.5327');
});
