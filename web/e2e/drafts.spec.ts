import { randomUUID } from 'node:crypto';
import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

/**
 * FR-UI-015: an open form keeps its text when the user goes to a different
 * view, presses Back or loads the page again. Save and Cancel end the draft.
 */

test('FR-UI-015 a new shooter keeps the text of the form', async ({ page }) => {
  const name = `Draft ${randomUUID().slice(0, 8)}`;
  await page.goto('/');
  await openSettings(page, 'Library');
  await page.getByRole('button', { name: 'New shooter' }).click();
  const form = page.getByRole('form', { name: 'New shooter' });
  await form.getByLabel('Name').fill(name);
  await form.getByLabel('Birth year').fill('2004');

  // A different settings group, a different view and Back.
  await openSettings(page, 'Sound');
  await openSettings(page, 'Library');
  await expect(form.getByLabel('Name')).toHaveValue(name);
  await page.goBack();
  await expect(page.getByRole('tab', { name: 'Live', exact: true })).toHaveAttribute('aria-selected', 'true');
  await page.goForward();
  await expect(form.getByLabel('Name')).toHaveValue(name);

  // A reload.
  await page.reload();
  await expect(form.getByLabel('Name')).toHaveValue(name);
  await expect(form.getByLabel('Birth year')).toHaveValue('2004');

  // Cancel ends the draft.
  await form.getByRole('button', { name: 'Cancel' }).click();
  await expect(form).toBeHidden();
  await page.reload();
  await expect(page.getByRole('button', { name: 'New shooter' })).toBeEnabled();
  await expect(form).toBeHidden();
});

test('FR-UI-015 the preset editor keeps the changes, and a second edit starts with the stored preset', async ({
  page,
  request,
}) => {
  const name = `Draft drill ${randomUUID().slice(0, 8)}`;
  const document = (await (await request.get('/api/v1/presets/drill_shot_after_beep')).json()) as object;
  const created = await request.post('/api/v1/presets', { data: { ...document, name } });
  expect(created.status()).toBe(201);
  const { id } = (await created.json()) as { id: string };
  type Stored = { phases: { windows: { open_s: number } }[] };
  const stored = async () =>
    ((await (await request.get(`/api/v1/presets/${id}`)).json()) as Stored).phases[0].windows.open_s;
  try {
    await page.goto('/');
    await openSettings(page, 'Library');
    const edit = page.getByRole('button', { name: `Edit ${name}` });
    const editor = page.getByRole('form', { name: 'Edit preset' });
    const openTime = editor.getByRole('group', { name: 'Phase 1: Beep drill' }).getByLabel('Open time (s)');
    await edit.click();
    await openTime.fill('12');
    await page.getByRole('tab', { name: 'Live', exact: true }).click();
    await page.goBack();
    await expect(openTime).toHaveValue('12');
    await page.reload();
    await expect(openTime).toHaveValue('12');
    expect(await stored()).toBe(10);
    // Cancel deletes the changes.
    await editor.getByRole('button', { name: 'Cancel' }).click();
    await edit.click();
    await expect(openTime).toHaveValue('10');
    // Save ends the draft.
    await openTime.fill('14');
    await page.reload();
    await editor.getByRole('button', { name: 'Save' }).click();
    await expect(editor).toBeHidden();
    expect(await stored()).toBe(14);
    await page.reload();
    await expect(edit).toBeVisible();
    await expect(editor).toBeHidden();
  } finally {
    await request.delete(`/api/v1/presets/${id}`);
  }
});
