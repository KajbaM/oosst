import { randomUUID } from 'node:crypto';
import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

// FR-PRO-001 against the simulator station: create, edit, archive and
// restore a shooter in Settings → Profiles. The names are unique, so the
// test does not depend on other rows in the shared library.
test('FR-PRO-001 creates, edits and archives a shooter profile', async ({ page, request }) => {
  const suffix = randomUUID().slice(0, 8);
  const name = `Ana ${suffix}`;
  const edited = `Ana K. ${suffix}`;
  await page.goto('/');
  await openSettings(page, 'Library');
  const band = page.locator('section.shooter-profiles');
  await expect(band.getByRole('heading', { name: 'Shooters' })).toBeVisible();

  // Create.
  await band.getByRole('button', { name: 'New shooter' }).click();
  const form = band.getByRole('form', { name: 'New shooter' });
  await form.getByLabel('Name').fill(name);
  await form.getByLabel('Shooting hand').selectOption('left');
  await form.getByLabel('Birth year').fill('2004');
  await form.getByRole('button', { name: 'Save shooter' }).click();
  await expect(form).toBeHidden();
  const list = band.getByRole('list', { name: 'Shooter profiles' });
  const row = list.getByRole('listitem').filter({ hasText: name });
  await expect(row).toContainText('Hand: Left · Eye: Right · Born 2004');
  let stored = (await (await request.get('/api/v1/shooters')).json()) as {
    shooters: { id: string; name: string; handedness: string; birth_year: number | null }[];
  };
  const created = stored.shooters.find((shooter) => shooter.name === name);
  expect(created).toMatchObject({ handedness: 'left', birth_year: 2004 });

  // Edit.
  await row.getByRole('button', { name: `Edit ${name}` }).click();
  const editForm = band.getByRole('form', { name: 'Edit shooter' });
  await expect(editForm.getByLabel('Name')).toHaveValue(name);
  await editForm.getByLabel('Name').fill(edited);
  await editForm.getByLabel('Dominant eye').selectOption('left');
  await editForm.getByLabel('Birth year').fill('');
  await editForm.getByLabel('Notes').fill('Closes the right eye');
  await editForm.getByRole('button', { name: 'Save shooter' }).click();
  await expect(editForm).toBeHidden();
  const editedRow = list.getByRole('listitem').filter({ hasText: edited });
  await expect(editedRow).toContainText('Hand: Left · Eye: Left');
  await expect(editedRow).toContainText('Closes the right eye');
  await expect(editedRow).not.toContainText('Born');

  // Archive: the shooter leaves the default list and the default API list.
  await editedRow.getByRole('button', { name: `Archive ${edited}` }).click();
  await expect(band.getByText(edited)).toHaveCount(0);
  stored = (await (await request.get('/api/v1/shooters')).json()) as typeof stored;
  expect(stored.shooters.some((shooter) => shooter.id === created?.id)).toBe(false);
  const one = (await (await request.get(`/api/v1/shooters/${created?.id}`)).json()) as { archived: boolean };
  expect(one.archived).toBe(true);

  // Show archived, then restore.
  await band.getByLabel('Show archived shooters').check();
  const archivedRow = list.getByRole('listitem').filter({ hasText: edited });
  await expect(archivedRow).toContainText('ARCHIVED');
  await archivedRow.getByRole('button', { name: `Restore ${edited}` }).click();
  await expect(archivedRow).not.toContainText('ARCHIVED');
  await band.getByLabel('Show archived shooters').uncheck();
  await expect(list.getByRole('listitem').filter({ hasText: edited })).toBeVisible();

  // An empty name is refused before the request.
  await band.getByRole('button', { name: 'New shooter' }).click();
  const empty = band.getByRole('form', { name: 'New shooter' });
  await empty.getByRole('button', { name: 'Save shooter' }).click();
  await expect(empty).toBeVisible();
  await empty.getByRole('button', { name: 'Cancel' }).click();
  await expect(empty).toBeHidden();
});
