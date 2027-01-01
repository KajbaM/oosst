import { expect, test } from '@playwright/test';
import { SETTINGS_GROUP_NAMES } from './settingsNav';

/**
 * FR-SET-013 (docs/13 §7): the Settings view shows one group at a time. A
 * vertical tab list selects the group. The keyboard moves the selection,
 * the URL hash and this browser keep the group.
 */

test('FR-SET-013 the tab list selects one group at a time with the keyboard', async ({ page }) => {
  await page.setViewportSize({ width: 1366, height: 768 });
  await page.goto('/');
  await page.getByRole('tab', { name: 'Settings', exact: true }).click();
  const list = page.getByRole('tablist', { name: 'Settings groups' });
  await expect(list).toHaveAttribute('aria-orientation', 'vertical');
  await expect(list.getByRole('tab')).toHaveText([...SETTINGS_GROUP_NAMES]);
  const tab = (name: string) => list.getByRole('tab', { name, exact: true });
  const heading = page.getByRole('heading', { level: 1 });

  // A new browser shows the Camera group. Only the selected tab is in the Tab order.
  await expect(tab('Camera')).toHaveAttribute('aria-selected', 'true');
  await expect(heading).toHaveText('Camera');
  await expect(list.locator('[role="tab"][tabindex="0"]')).toHaveCount(1);
  const panel = page.getByRole('tabpanel');
  await expect(panel).toHaveAttribute('aria-labelledby', 'settings-tab-camera');

  // The arrow keys, Home and End move the selection and the focus.
  await tab('Camera').focus();
  await page.keyboard.press('ArrowDown');
  await expect(tab('Detection')).toBeFocused();
  await expect(tab('Detection')).toHaveAttribute('aria-selected', 'true');
  await expect(heading).toHaveText('Detection');
  await expect(page.getByRole('region', { name: 'Detection methods' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Camera device' })).toHaveCount(0);
  await page.keyboard.press('End');
  await expect(tab('Station')).toBeFocused();
  await expect(heading).toHaveText('Station');
  await page.keyboard.press('ArrowDown');
  await expect(tab('Camera')).toBeFocused();
  await page.keyboard.press('ArrowUp');
  await expect(tab('Station')).toHaveAttribute('aria-selected', 'true');
  await expect(page).toHaveURL(/#settings\/station$/);
  expect(await page.evaluate(() => localStorage.getItem('oosst.v1.view.settings.group'))).toBe('station');

  // The panel is next to the tab list on a laptop screen.
  const listBox = await list.boundingBox();
  const panelBox = await panel.boundingBox();
  expect(listBox && panelBox && listBox.x + listBox.width <= panelBox.x).toBe(true);

  // Leaving the view removes the hash; the view opens again at the stored group.
  await page.getByRole('tab', { name: 'Live', exact: true }).click();
  await expect(page).not.toHaveURL(/#settings/);
  await page.getByRole('tab', { name: 'Settings', exact: true }).click();
  await expect(heading).toHaveText('Station');
});

test('FR-SET-013 a settings link opens the Settings view at its group', async ({ page }) => {
  await page.goto('/#settings/sound');
  await expect(page.getByRole('tab', { name: 'Settings', exact: true })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await expect(page.getByRole('tab', { name: 'Sound', exact: true })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await expect(page.getByRole('heading', { name: 'Microphone level' })).toBeVisible();

  // A hash change selects the group while the view shows.
  await page.evaluate(() => {
    window.location.hash = '#settings/library';
  });
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Library');
  await expect(page.getByRole('heading', { name: 'Shooters' })).toBeVisible();

  // A reload keeps the group of the link.
  await page.reload();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Library');
});

test('FR-SET-013 the detector parameters are closed until the user opens them', async ({ page }) => {
  await page.goto('/#settings/detection');
  const advanced = page.locator('details.settings-advanced');
  await expect(advanced).not.toHaveAttribute('open', '');
  await expect(page.getByRole('form', { name: 'D1 · threshold blob' })).toBeHidden();
  await advanced.getByText('Advanced parameters', { exact: false }).click();
  await expect(page.getByRole('form', { name: 'D1 · threshold blob' })).toBeVisible();
  await expect(page.getByRole('form', { name: 'Detector parameters' })).toBeVisible();
});

test('FR-SET-013 the phone layout shows the groups as a row without page scroll', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  // A device path of Windows has no space and is longer than the screen. The
  // test has its own camera, because a computer of the CI has none.
  const camera = {
    id: 'cam-long-path',
    name: 'Camera',
    path: `//?/usb#vid_1234&pid_5678&mi_00#${'7&2f0a3b1c&0&0000'.repeat(5)}/global`,
    bus: null,
    driver: null,
    available: false,
    diagnostic: null,
  };
  await page.route('**/api/v1/devices/cameras', (route) => route.fulfill({ json: [camera] }));
  await page.route('**/api/v1/settings', async (route) => {
    const settings = (await (await route.fetch()).json()) as object;
    await route.fulfill({ json: { ...settings, selected_device_id: camera.id } });
  });
  await page.goto('/#settings/station');
  const list = page.getByRole('tablist', { name: 'Settings groups' });
  await expect(list).toBeVisible();
  const listBox = await list.boundingBox();
  const panelBox = await page.getByRole('tabpanel').boundingBox();
  expect(listBox && panelBox && listBox.y + listBox.height <= panelBox.y).toBe(true);
  for (const [group, title] of [
    ['camera', 'Camera'],
    ['detection', 'Detection'],
    ['calibration', 'Calibration'],
    ['sound', 'Sound'],
    ['display', 'Scoring and display'],
    ['library', 'Library'],
    ['station', 'Station'],
  ]) {
    await page.evaluate((hash) => (window.location.hash = hash), `#settings/${group}`);
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(title);
    if (group === 'camera') await expect(page.getByLabel('Camera identity')).toBeVisible();
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(overflow, group).toBeLessThanOrEqual(0);
  }
});

test('FR-SET-013 the phone layout shows the complete tab of the selected group', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/#settings/station');
  const tab = (name: string) =>
    page.getByRole('tablist', { name: 'Settings groups' }).getByRole('tab', { name, exact: true });
  await expect(tab('Station')).toBeInViewport({ ratio: 1 });
  for (const [group, name] of [
    ['camera', 'Camera'],
    ['display', 'Scoring and display'],
  ]) {
    await page.evaluate((hash) => (window.location.hash = hash), `#settings/${group}`);
    await expect(tab(name)).toHaveAttribute('aria-selected', 'true');
    await expect(tab(name)).toBeInViewport({ ratio: 1 });
  }
  expect(await page.evaluate(() => window.scrollY)).toBe(0);
});

/** On a phone, the text with the range of a control was above its reset button. */
test('FR-UI-007 the camera controls on a phone have a wide slider and a free reset button', async ({
  page,
}) => {
  const camera = { id: 'cam-phone', name: 'Camera', path: 'cam', bus: null, driver: null, available: true };
  const control = {
    id: '9963776',
    name: 'Brightness',
    kind: 'int',
    minimum: 0,
    maximum: 255,
    step: 1,
    default: 128,
    current: 128,
    read_only: false,
    inactive: false,
    grabbed: false,
    menu: null,
    saved_value: null,
    reapply_error: null,
  };
  await page.addInitScript(() => {
    if (window.location.protocol !== 'about:') localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
  });
  await page.route('**/api/v1/devices/cameras', (route) =>
    route.fulfill({ json: [{ ...camera, diagnostic: null }] }),
  );
  await page.route('**/api/v1/devices/cameras/*/controls', (route) => route.fulfill({ json: [control] }));
  await page.route('**/api/v1/settings', async (route) => {
    const settings = (await (await route.fetch()).json()) as object;
    await route.fulfill({ json: { ...settings, selected_device_id: camera.id } });
  });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/#settings/camera');
  const row = page.locator('.control-row');
  await row.getByRole('button', { name: 'Reset Brightness' }).click({ trial: true });
  expect((await row.getByRole('slider').boundingBox())!.width).toBeGreaterThan(150);
  await expect(row).toContainText('0 to 255 · default 128');
});
