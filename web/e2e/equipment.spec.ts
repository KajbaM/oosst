import { randomUUID } from 'node:crypto';
import { expect, test, type APIRequestContext, type Locator, type Page } from '@playwright/test';
import { openSettings, selectSettingsGroup } from './settingsNav';

interface Profile {
  id: string;
  name: string;
  gun_type: string;
  projectile_mm: number | null;
  notes: string;
  detection: { tracking?: { roi_factor?: number } };
}

async function equipment(request: APIRequestContext): Promise<{ equipment: Profile[]; current_id: string }> {
  return (await (await request.get('/api/v1/equipment')).json()) as {
    equipment: Profile[];
    current_id: string;
  };
}

/** Sets the equip-scoped search window in the Tracking section; the value applies when the field loses the focus. */
async function setSearchWindow(page: Page, value: string) {
  const tracking = page.getByRole('region', { name: 'Tracking and detection' });
  const field = tracking.locator('#setting-tracking-roi_factor');
  await field.fill(value);
  const saved = page.waitForResponse(
    (response) => response.url().endsWith('/api/v1/settings/app') && response.request().method() === 'PATCH',
  );
  // FR-SET-001: a valid value applies when the field loses the focus.
  await field.blur();
  expect((await saved).ok()).toBe(true);
}

/**
 * Makes the profile of `row` current. Other tests share the station, so
 * the station can refuse the change with 409 while their session runs.
 * The helper tries again until the change succeeds.
 */
async function makeCurrent(row: Locator, name: string) {
  await expect(async () => {
    if (!(await row.textContent())?.includes('CURRENT')) {
      await row.getByRole('button', { name: `Make ${name} current` }).click({ timeout: 2000 });
    }
    await expect(row).toContainText('CURRENT', { timeout: 2000 });
  }).toPass({ timeout: 60_000 });
}

// FR-PRO-002 against the simulator station: create and edit two equipment
// profiles in Settings → Profiles, save a different equip setting under
// each and switch the current profile. The names are unique, so the test
// does not depend on other rows. The test restores the current profile.
test('FR-PRO-002 equipment profiles are created, edited and selected', async ({ page, request }) => {
  const suffix = randomUUID().slice(0, 8);
  const pistol = `Pistol ${suffix}`;
  const rifle = `Rifle ${suffix}`;
  const original = (await equipment(request)).current_id;
  try {
    await page.goto('/');
    await openSettings(page, 'Library');
    const band = page.locator('section.equipment-profiles');
    await expect(band.getByRole('heading', { name: 'Equipment' })).toBeVisible();
    const list = band.getByRole('list', { name: 'Equipment profiles' });

    // Create two profiles.
    await band.getByRole('button', { name: 'New equipment profile' }).click();
    let form = band.getByRole('form', { name: 'New equipment profile' });
    await form.getByLabel('Name').fill(pistol);
    // FR-PRO-002 "Gun type gives the live fire mode": the form names it.
    await form.getByLabel('Gun type').selectOption('pistol_22');
    await expect(form.getByText('Live shots: cartridge')).toBeVisible();
    await form.getByLabel('Gun type').selectOption('air_pistol');
    await expect(form.getByText('Live shots: air')).toBeVisible();
    await form.getByLabel('Projectile diameter (mm)').fill('4.5');
    await form.getByRole('button', { name: 'Save equipment profile' }).click();
    await expect(form).toBeHidden();
    const pistolRow = list.getByRole('listitem').filter({ hasText: pistol });
    await expect(pistolRow).toContainText('Air pistol · Projectile 4.50 mm');

    await band.getByRole('button', { name: 'New equipment profile' }).click();
    form = band.getByRole('form', { name: 'New equipment profile' });
    await form.getByLabel('Name').fill(rifle);
    await form.getByLabel('Gun type').selectOption('air_rifle');
    await form.getByRole('button', { name: 'Save equipment profile' }).click();
    await expect(form).toBeHidden();
    const rifleRow = list.getByRole('listitem').filter({ hasText: rifle });
    await expect(rifleRow).toContainText('Air rifle · Projectile of the discipline');

    // Edit: an out-of-range projectile is refused before the request.
    await rifleRow.getByRole('button', { name: `Edit ${rifle}` }).click();
    form = band.getByRole('form', { name: 'Edit equipment profile' });
    await expect(form.getByLabel('Name')).toHaveValue(rifle);
    await form.getByLabel('Projectile diameter (mm)').fill('0');
    await form.getByRole('button', { name: 'Save equipment profile' }).click();
    await expect(band.getByRole('alert')).toHaveText(
      'Enter a projectile diameter more than 0 mm and 20 mm or less.',
    );
    await form.getByLabel('Projectile diameter (mm)').fill('4.49');
    await form.getByLabel('Notes').fill('Match rifle');
    await form.getByRole('button', { name: 'Save equipment profile' }).click();
    await expect(form).toBeHidden();
    await expect(rifleRow).toContainText('Air rifle · Projectile 4.49 mm');
    await expect(rifleRow).toContainText('Match rifle');
    let stored = await equipment(request);
    const pistolId = stored.equipment.find((profile) => profile.name === pistol)?.id ?? '';
    const rifleId = stored.equipment.find((profile) => profile.name === rifle)?.id ?? '';
    expect(stored.equipment.find((profile) => profile.id === rifleId)).toMatchObject({
      gun_type: 'air_rifle',
      projectile_mm: 4.49,
      notes: 'Match rifle',
    });

    // Select the pistol profile and save a search window into it. The
    // values stay near the default 2.0 for the sessions of other tests.
    const tracking = page.getByRole('region', { name: 'Tracking and detection' });
    const searchWindow = tracking.locator('#setting-tracking-roi_factor');
    // FR-SET-013: the profiles are in the Library group, the tracking in the Detection group.
    await makeCurrent(pistolRow, pistol);
    await selectSettingsGroup(page, 'Detection');
    await expect(tracking).toContainText(`Saved to equipment profile: ${pistol}`);
    await setSearchWindow(page, '2.1');

    // Select the rifle profile and save a different search window into it.
    await selectSettingsGroup(page, 'Library');
    await makeCurrent(rifleRow, rifle);
    await expect(pistolRow).not.toContainText('CURRENT');
    await selectSettingsGroup(page, 'Detection');
    await expect(tracking).toContainText(`Saved to equipment profile: ${rifle}`);
    await setSearchWindow(page, '2.2');

    // Select the pistol profile again: the page shows its value.
    await selectSettingsGroup(page, 'Library');
    await makeCurrent(pistolRow, pistol);
    await selectSettingsGroup(page, 'Detection');
    await expect(tracking).toContainText(`Saved to equipment profile: ${pistol}`);
    await expect(searchWindow).toHaveValue('2.1');
    stored = await equipment(request);
    expect(stored.current_id).toBe(pistolId);
    const roi = (id: string) =>
      stored.equipment.find((profile) => profile.id === id)?.detection.tracking?.roi_factor;
    expect(roi(pistolId)).toBe(2.1);
    expect(roi(rifleId)).toBe(2.2);

    // While a session runs the station refuses the change with 409.
    await page.route('**/api/v1/equipment/current', (route) =>
      route.fulfill({
        status: 409,
        contentType: 'application/json',
        body: JSON.stringify({
          error: { code: 'conflict', message: 'End the session before you change the equipment' },
        }),
      }),
    );
    await selectSettingsGroup(page, 'Library');
    await rifleRow.getByRole('button', { name: `Make ${rifle} current` }).click();
    await expect(band.getByRole('alert')).toHaveText(
      'Could not change the current equipment profile: End the session before you change the equipment',
    );
    await expect(pistolRow).toContainText('CURRENT');
    await selectSettingsGroup(page, 'Detection');
    await expect(tracking).toContainText(`Saved to equipment profile: ${pistol}`);
  } finally {
    // Restore the current profile. A parallel session can delay the change.
    await expect(async () => {
      const response = await request.put('/api/v1/equipment/current', { data: { id: original } });
      expect(response.status()).toBe(200);
    }).toPass({ timeout: 60_000 });
  }
});
