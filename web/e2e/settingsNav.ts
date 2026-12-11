import { expect, type Page } from '@playwright/test';

/** The group names of the Settings view (FR-SET-013, docs/13 §7). */
export type SettingsGroupName =
  'Camera' | 'Detection' | 'Calibration' | 'Sound' | 'Scoring and display' | 'Library' | 'Station';

/** The groups in the order of the tab list. */
export const SETTINGS_GROUP_NAMES: readonly SettingsGroupName[] = [
  'Camera',
  'Detection',
  'Calibration',
  'Sound',
  'Scoring and display',
  'Library',
  'Station',
];

/** Opens the Settings view and selects a group of it. */
export async function openSettings(page: Page, group: SettingsGroupName): Promise<void> {
  await page.getByRole('tab', { name: 'Settings', exact: true }).click();
  await selectSettingsGroup(page, group);
}

/** Selects a group of the Settings view, which shows already. */
export async function selectSettingsGroup(page: Page, group: SettingsGroupName): Promise<void> {
  const tab = page
    .getByRole('tablist', { name: 'Settings groups' })
    .getByRole('tab', { name: group, exact: true });
  await tab.click();
  await expect(tab).toHaveAttribute('aria-selected', 'true');
}

/** Opens the closed "Advanced parameters" part of the Detection group. */
export async function openAdvanced(page: Page): Promise<void> {
  const details = page.locator('details.settings-advanced');
  if ((await details.getAttribute('open')) === null) await details.locator('summary').click();
  await expect(details).toHaveAttribute('open', '');
}
