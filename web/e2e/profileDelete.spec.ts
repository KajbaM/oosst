import { randomUUID } from 'node:crypto';
import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

// FR-PRO-001, FR-PRO-002 against the simulator station: the station keeps
// a shooter that an equipment profile uses, and deletes both profiles when
// nothing uses them. The names are unique, so the test does not depend on
// other rows of the shared library.
test('FR-PRO-001 FR-PRO-002 deletes a profile that nothing uses', async ({ page, request }) => {
  const suffix = randomUUID().slice(0, 8);
  const shooterName = `Cene ${suffix}`;
  const equipmentName = `Loan pistol ${suffix}`;
  const shooter = (await (
    await request.post('/api/v1/shooters', { data: { name: shooterName } })
  ).json()) as {
    id: string;
  };
  const created = await request.post('/api/v1/equipment', {
    data: { name: equipmentName, shooter_id: shooter.id },
  });
  expect(created.status()).toBe(201);
  const equipment = (await created.json()) as { id: string };

  await page.goto('/');
  await openSettings(page, 'Library');
  const shooters = page.locator('section.shooter-profiles:not(.equipment-profiles)');
  const shooterRow = shooters.getByRole('listitem').filter({ hasText: shooterName });
  const profiles = page.locator('section.equipment-profiles');
  const equipmentRow = profiles.getByRole('listitem').filter({ hasText: equipmentName });

  // Cancel keeps the shooter.
  await shooterRow.getByRole('button', { name: `Delete ${shooterName}` }).click();
  await expect(shooterRow).toContainText(`Delete ${shooterName}? You cannot undo this.`);
  await shooterRow.getByRole('button', { name: 'Cancel' }).click();
  await expect(shooterRow.getByRole('button', { name: `Edit ${shooterName}` })).toBeVisible();

  // The equipment profile uses the shooter: the station gives the reason.
  await shooterRow.getByRole('button', { name: `Delete ${shooterName}` }).click();
  await shooterRow.getByRole('button', { name: 'Delete shooter' }).click();
  await expect(shooters.getByRole('alert')).toHaveText(
    'Could not delete the shooter: This shooter has sessions or equipment profiles. Archive the shooter instead',
  );
  await expect(shooterRow).toBeVisible();

  // The current equipment profile has no active Delete button.
  const currentRow = profiles
    .getByRole('listitem')
    .filter({ has: page.getByText('CURRENT', { exact: true }) });
  await expect(currentRow.getByRole('button', { name: /^Delete / })).toBeDisabled();

  await equipmentRow.getByRole('button', { name: `Delete ${equipmentName}` }).click();
  await equipmentRow.getByRole('button', { name: 'Delete equipment profile' }).click();
  await expect(equipmentRow).toHaveCount(0);
  expect((await request.get(`/api/v1/equipment/${equipment.id}`)).status()).toBe(404);

  await shooterRow.getByRole('button', { name: `Delete ${shooterName}` }).click();
  await shooterRow.getByRole('button', { name: 'Delete shooter' }).click();
  await expect(shooterRow).toHaveCount(0);
  await expect(shooters.getByRole('alert')).toHaveCount(0);
  expect((await request.get(`/api/v1/shooters/${shooter.id}`)).status()).toBe(404);
});
