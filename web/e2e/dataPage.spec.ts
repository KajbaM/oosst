import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

/**
 * Settings → Data (FR-SET-009). The location, the backup list and Backup
 * now use the shared station. Restore and Delete all sessions are mocked,
 * so the shared library keeps its sessions; the station behaviour has its
 * own test (`crates/oosst-station/tests/data_page.rs`).
 */
test('FR-SET-009 NFR-REL-006 data page shows backups, backs up, restores and deletes after confirmation', async ({
  page,
}) => {
  const writes: string[] = [];
  await page.route(/\/api\/v1\/data\/(restore|delete-sessions)$/, (route) => {
    const path = new URL(route.request().url()).pathname;
    writes.push(`${path.split('/').pop()}:${route.request().postData() ?? ''}`);
    return route.fulfill({
      json: path.endsWith('restore') ? { restored: 'x', safety: {} } : { deleted: 3, safety: {} },
    });
  });
  await page.goto('/');
  await openSettings(page, 'Station');
  const band = page.getByRole('region', { name: 'Data' });
  await expect(band.getByTestId('library-path')).not.toHaveText('');
  const rows = band.getByRole('list', { name: 'Backups' }).getByRole('listitem');
  const before = await rows.count();
  await band.getByRole('button', { name: 'Backup now' }).click();
  await expect(band.getByRole('status')).toHaveText('The backup is written.');
  await expect(rows).toHaveCount(before + 1);
  await expect(band.locator('li[data-kind="manual"]').first()).toContainText('MANUAL');

  // Restore asks first; Cancel sends nothing.
  await rows
    .first()
    .getByRole('button', { name: /^Restore the backup of/ })
    .click();
  const confirm = band.getByRole('dialog', { name: 'Confirm the restore' });
  await confirm.getByRole('button', { name: 'Cancel' }).click();
  await expect(confirm).toHaveCount(0);
  await rows
    .first()
    .getByRole('button', { name: /^Restore the backup of/ })
    .click();
  await confirm.getByRole('button', { name: 'Restore' }).click();
  await expect(band.getByRole('status')).toHaveText('The backup is restored.');

  // Delete of one backup asks first. The backup of this test goes away.
  const kept = await rows.count();
  const manual = band.locator('li[data-kind="manual"]').first();
  await manual.getByRole('button', { name: /^Delete the backup of/ }).click();
  const removeBackup = band.getByRole('dialog', { name: 'Confirm the delete of the backup' });
  await page.keyboard.press('Escape');
  await expect(removeBackup).toHaveCount(0);
  await expect(rows).toHaveCount(kept);
  await manual.getByRole('button', { name: /^Delete the backup of/ }).click();
  await removeBackup.getByRole('button', { name: 'Delete' }).click();
  await expect(band.getByRole('status')).toHaveText('The backup is deleted.');
  await expect(rows).toHaveCount(kept - 1);
  await expect(band.getByTestId('free-space')).toHaveText(/[KMGT]iB$/);

  // Delete needs the typed word.
  await band.getByRole('button', { name: 'Delete all sessions' }).click();
  const remove = band.getByRole('dialog', { name: 'Confirm the delete' });
  const yes = remove.getByRole('button', { name: 'Delete all sessions' });
  await expect(yes).toBeDisabled();
  await remove.getByRole('textbox').fill('DELETE');
  await yes.click();
  await expect(band.getByRole('status')).toHaveText('3 sessions are deleted.');
  expect(writes).toHaveLength(2);
  expect(writes[0]).toMatch(/^restore:\{"name":"oosst-/);
  expect(writes[1]).toBe('delete-sessions:{"confirm":"DELETE"}');
});
