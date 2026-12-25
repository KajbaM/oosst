import { Buffer } from 'node:buffer';
import { randomUUID } from 'node:crypto';
import { readFileSync } from 'node:fs';
import type { APIRequestContext, Page } from '@playwright/test';
import { expect, test } from '@playwright/test';
import { openSettings as openSettingsGroup } from './settingsNav';

interface PresetItem {
  id: string;
  name: string;
  source: 'builtin' | 'custom' | 'imported';
}

async function presetList(request: APIRequestContext): Promise<PresetItem[]> {
  return (await (await request.get('/api/v1/presets')).json()) as PresetItem[];
}

async function openSettings(page: Page) {
  await page.goto('/');
  await openSettingsGroup(page, 'Library');
}

// An open session of a former test of this station hides the New session
// button.
test.beforeAll(async ({ request }) => {
  await request.post('/api/v1/session/action', { data: { name: 'session.end' } });
});

// FR-SET-007 against the simulator station: Settings → Presets lists the
// built-in presets as read-only and the custom presets with Delete.
test('FR-SET-007 presets page lists built-in and custom presets', async ({ page, request }) => {
  const suffix = randomUUID().slice(0, 8);
  const name = `Listed ${suffix}`;
  const document = (await (await request.get('/api/v1/presets/free_training')).json()) as object;
  const created = await request.post('/api/v1/presets', { data: { ...document, name } });
  expect(created.status()).toBe(201);
  const { id } = (await created.json()) as { id: string };

  await openSettings(page);
  const band = page.locator('section.preset-library');
  await expect(band.getByRole('heading', { name: 'Presets' })).toBeVisible();
  const list = band.getByRole('list', { name: 'Session presets' });
  const builtIn = (await presetList(request)).filter((item) => item.source === 'builtin');
  expect(builtIn.length).toBeGreaterThan(0);
  for (const item of builtIn) {
    const row = list.getByRole('listitem').filter({ hasText: item.name }).first();
    await expect(row).toContainText('BUILT-IN');
    await expect(row.getByRole('button', { name: `Copy ${item.name}` })).toBeVisible();
    await expect(row.getByRole('button', { name: `Export ${item.name}` })).toBeVisible();
  }
  // A built-in preset has no Delete control.
  await expect(band.getByRole('button', { name: 'Delete Free training' })).toHaveCount(0);

  const row = list.getByRole('listitem').filter({ hasText: name });
  await expect(row).toContainText('CUSTOM');
  await row.getByRole('button', { name: `Delete ${name}` }).click();
  // Delete asks for a confirmation first. Cancel keeps the preset.
  await row.getByRole('button', { name: 'Cancel' }).click();
  expect((await request.get(`/api/v1/presets/${id}`)).status()).toBe(200);
  await row.getByRole('button', { name: `Delete ${name}` }).click();
  await row.getByRole('button', { name: 'Delete preset' }).click();
  await expect(list.getByRole('listitem').filter({ hasText: name })).toHaveCount(0);
  expect((await request.get(`/api/v1/presets/${id}`)).status()).toBe(404);
});

// FR-SET-007, FR-SCO-008: Settings → Targets lists the targets with a
// rendered preview. Built-in targets are read-only: Copy and Export only.
test('FR-SET-007 targets page lists built-in targets read-only', async ({ page, request }) => {
  const targets = (
    (await (await request.get('/api/v1/targets')).json()) as { id: string; name: string; source: string }[]
  ).filter((target) => target.source === 'builtin');
  expect(targets.length).toBeGreaterThan(0);
  await openSettings(page);
  const band = page.locator('section.target-library');
  await expect(band.getByRole('heading', { name: 'Targets' })).toBeVisible();
  const list = band.getByRole('list', { name: 'Targets' });
  await expect(list.locator('li[data-source="builtin"]')).toHaveCount(targets.length);
  for (const target of targets) {
    const row = list.locator('li[data-source="builtin"]').filter({ hasText: target.name });
    await expect(row).toContainText('READ-ONLY');
    const preview = row.getByRole('img', { name: `Preview of ${target.name}` });
    await expect(preview).toBeVisible();
    // The preview draws the target face: the canvas has dark pixels.
    await expect
      .poll(() =>
        preview.evaluate((canvas: HTMLCanvasElement) => {
          const context = canvas.getContext('2d');
          if (!context) return 0;
          const { data } = context.getImageData(0, 0, canvas.width, canvas.height);
          let dark = 0;
          for (let index = 0; index < data.length; index += 4) {
            if (data[index + 3] > 0 && data[index] < 60) dark += 1;
          }
          return dark;
        }),
      )
      .toBeGreaterThan(0);
  }
  // A built-in row has Copy and Export, never Edit or Delete.
  const builtin = list.locator('li[data-source="builtin"]').first();
  await expect(builtin.getByRole('button', { name: /^Copy / })).toBeVisible();
  await expect(builtin.getByRole('button', { name: /^Export / })).toBeVisible();
  await expect(builtin.getByRole('button', { name: /^(Edit|Delete) / })).toHaveCount(0);
});

// FR-MOD-005: copy a built-in preset to a new name, find it in the New
// session dialog, export it, import the file again, and see the refusal
// of a file with an unknown field.
test('FR-MOD-005 copy, export and import a preset', async ({ page, request }) => {
  const suffix = randomUUID().slice(0, 8);
  const copyName = `AP copy ${suffix}`;
  const source = (await presetList(request)).find((item) => item.id === 'issf_10m_ap_qualification');
  expect(source).toBeDefined();
  const sourceName = source?.name ?? '';

  await openSettings(page);
  const band = page.locator('section.preset-library');
  const list = band.getByRole('list', { name: 'Session presets' });

  // Copy.
  await list
    .getByRole('listitem')
    .filter({ hasText: sourceName })
    .first()
    .getByRole('button', { name: `Copy ${sourceName}` })
    .click();
  const form = band.getByRole('form', { name: 'Copy preset' });
  await expect(form.getByLabel('Name')).toHaveValue(`${sourceName} (copy)`);
  await form.getByLabel('Name').fill(copyName);
  await form.getByRole('button', { name: 'Save copy' }).click();
  await expect(form).toBeHidden();
  const copyRow = list.getByRole('listitem').filter({ hasText: copyName });
  await expect(copyRow).toContainText('CUSTOM');
  const copy = (await presetList(request)).find((item) => item.name === copyName);
  expect(copy?.source).toBe('custom');
  expect(copy?.id).toMatch(/^custom_[0-9a-f]+$/);
  const copyId = copy?.id ?? '';
  const sourceDocument = (await (
    await request.get('/api/v1/presets/issf_10m_ap_qualification')
  ).json()) as Record<string, unknown>;
  const copyDocument = (await (await request.get(`/api/v1/presets/${copyId}`)).json()) as Record<
    string,
    unknown
  >;
  expect(copyDocument).toEqual({ ...sourceDocument, id: copyId, name: copyName });

  // The New session dialog lists the copy.
  await page.getByRole('tab', { name: 'Live' }).click();
  await page.getByRole('button', { name: 'New session' }).click();
  const presetSelect = page.getByRole('combobox', { name: 'Session preset' });
  await expect(presetSelect.locator('option', { hasText: copyName })).toHaveCount(1);
  await page.getByRole('button', { name: 'Close dialog' }).click();

  // Export.
  await openSettingsGroup(page, 'Library');
  const downloadEvent = page.waitForEvent('download');
  await copyRow.getByRole('button', { name: `Export ${copyName}` }).click();
  const download = await downloadEvent;
  expect(download.suggestedFilename()).toBe(`${copyId}.json`);
  const exportedText = readFileSync(await download.path(), 'utf8');
  expect(JSON.parse(exportedText)).toEqual(copyDocument);

  // Import the exported file: same content, a new id.
  await band.getByLabel('Import preset file').setInputFiles({
    name: `${copyId}.json`,
    mimeType: 'application/json',
    buffer: Buffer.from(exportedText),
  });
  const importedRow = list
    .getByRole('listitem')
    .filter({ hasText: copyName })
    .filter({ hasText: 'IMPORTED' });
  await expect(importedRow).toHaveCount(1);
  const imported = (await presetList(request)).find(
    (item) => item.name === copyName && item.source === 'imported',
  );
  expect(imported?.id).not.toBe(copyId);
  const importedDocument = (await (await request.get(`/api/v1/presets/${imported?.id}`)).json()) as Record<
    string,
    unknown
  >;
  expect(importedDocument).toEqual({ ...copyDocument, id: imported?.id });

  // An unknown field is refused, and the page shows the problem.
  const before = (await presetList(request)).length;
  await band.getByLabel('Import preset file').setInputFiles({
    name: 'bad.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify({ ...copyDocument, colour: 'red' })),
  });
  const alert = band.getByRole('alert');
  await expect(alert).toContainText('Could not import the preset');
  await expect(alert).toContainText('colour');
  expect((await presetList(request)).length).toBe(before);
});

// FR-MOD-005: the editor shows the core problem text at the field, the
// station refuses the save, a valid change is saved, and the timeline
// shows the total and the signal times that the core calculates.
test('FR-MOD-005 editor shows validation problems and the timeline preview', async ({ page, request }) => {
  const name = `Beep drill ${randomUUID().slice(0, 8)}`;
  const document = (await (await request.get('/api/v1/presets/drill_shot_after_beep')).json()) as object;
  const created = await request.post('/api/v1/presets', { data: { ...document, name } });
  expect(created.status()).toBe(201);
  const { id } = (await created.json()) as { id: string };
  type Stored = { phases: { max_shots: number | null; windows: { open_s: number } }[] };
  const stored = async () => (await (await request.get(`/api/v1/presets/${id}`)).json()) as Stored;

  await openSettings(page);
  const band = page.locator('section.preset-library');
  const row = band
    .getByRole('list', { name: 'Session presets' })
    .getByRole('listitem')
    .filter({ hasText: name });
  // A built-in preset has no Edit control.
  await expect(band.getByRole('button', { name: 'Edit Free training' })).toHaveCount(0);
  await row.getByRole('button', { name: `Edit ${name}` }).click();
  const editor = band.getByRole('form', { name: 'Edit preset' });
  const phase = editor.getByRole('group', { name: 'Phase 1: Beep drill' });

  // A window shorter than 1 s: the core problem shows at the field.
  const openTime = phase.getByLabel('Open time (s)');
  await openTime.fill('0.5');
  await expect(phase.locator('[data-field="phases[0].windows.open_s"]')).toContainText(
    'phase 0: open_s must be at least 1 s',
  );
  // A timed phase without a shot limit (no max_shots, windows of 0 shots):
  // the problem shows at end_when.
  await phase.getByLabel('Shot limit').fill('');
  await phase.getByLabel('Shots', { exact: true }).fill('0');
  await expect(phase.locator('[data-field="phases[0].end_when"]')).toContainText(
    'end_when contains "shots" but the shot limit is missing or zero',
  );
  // The station refuses the save and keeps the stored preset.
  await editor.getByRole('button', { name: 'Save' }).click();
  const alert = editor.getByRole('alert');
  await expect(alert).toContainText('Could not save the preset');
  await expect(alert).toContainText('open_s must be at least 1 s');
  expect((await stored()).phases[0].windows.open_s).toBe(10);
  expect((await stored()).phases[0].max_shots).toBe(10);

  // Correct values: the timeline shows the total and the signal times.
  await openTime.fill('12');
  await phase.getByLabel('Shot limit').fill('10');
  await phase.getByLabel('Shots', { exact: true }).fill('1');
  await expect(phase.locator('.preset-problems')).toHaveCount(0);
  await editor.getByRole('tab', { name: 'Timeline' }).click();
  const timeline = editor.getByRole('tabpanel', { name: 'Timeline' });
  // 10 series of 0 s + 4–8 s + 12 s, with 10 s between them.
  await expect(timeline).toContainText('Total: 4:10.0–4:50.0');
  const signals = timeline.getByRole('table', { name: 'Signal times' });
  await expect(signals.getByRole('row').filter({ hasText: 'beep short' }).first()).toContainText(
    '0:04.0–0:08.0',
  );
  await expect(signals.getByRole('row').filter({ hasText: 'light red' }).first()).toContainText(
    '0:16.0–0:20.0',
  );

  await editor.getByRole('button', { name: 'Save' }).click();
  await expect(editor).toBeHidden();
  expect((await stored()).phases[0].windows.open_s).toBe(12);
  await request.delete(`/api/v1/presets/${id}`);
});

// FR-SCO-008: copy a built-in target in the editor, see the core
// validation and the preview, edit the copy, export, delete and import it.
test('FR-SCO-008 copy, edit, validate, export, delete and import a custom target', async ({
  page,
  request,
}) => {
  const suffix = randomUUID().slice(0, 8);
  const name = `Club pistol ${suffix}`;
  await openSettings(page);
  const band = page.locator('section.target-library');
  const list = band.getByRole('list', { name: 'Targets' });
  await band.getByRole('button', { name: 'Copy 10 m Air Pistol' }).click();
  const editor = band.getByRole('region', { name: /New target from/ });
  await editor.getByLabel('Name').fill(name);
  // A black diameter of 0 mm: the core refuses it and Save is disabled.
  await editor.getByLabel('Black diameter (mm)').fill('0');
  await expect(editor.getByRole('alert')).not.toHaveText('');
  await expect(editor.getByRole('button', { name: 'Save target' })).toBeDisabled();
  await expect(editor.getByRole('img', { name: 'Preview of the edited target' })).toBeVisible();
  await editor.getByLabel('Black diameter (mm)').fill('59.5');
  await expect(editor.getByRole('alert')).toHaveCount(0);
  await editor.getByRole('button', { name: 'Save target' }).click();
  await expect(editor).toHaveCount(0);
  const row = list.locator('li[data-source="custom"]').filter({ hasText: name });
  await expect(row).toContainText('CUSTOM · VERSION 1');

  // The New session dialog offers the custom target.
  await page.getByRole('tab', { name: 'Live' }).click();
  await page.getByRole('button', { name: 'New session' }).click();
  await expect(page.locator('option', { hasText: name })).toHaveCount(1);
  await page.getByRole('button', { name: 'Close dialog' }).click();
  await openSettingsGroup(page, 'Library');

  // Edit: remove the outer ring; the version grows.
  await row.getByRole('button', { name: `Edit ${name}` }).click();
  const edit = band.getByRole('region', { name: `Edit ${name}` });
  const rings = edit.getByRole('table', { name: 'Rings' }).locator('tbody tr');
  const count = await rings.count();
  await edit.getByRole('button', { name: `Remove ring ${count}` }).click();
  await expect(rings).toHaveCount(count - 1);
  await edit.getByRole('button', { name: 'Save target' }).click();
  await expect(row).toContainText('CUSTOM · VERSION 2');

  // Export, delete after the confirmation, import the exported file.
  const download = page.waitForEvent('download');
  await row.getByRole('button', { name: `Export ${name}` }).click();
  const file = await download;
  const exported = readFileSync(await file.path(), 'utf8');
  expect((JSON.parse(exported) as { rings: unknown[] }).rings).toHaveLength(count - 1);
  await row.getByRole('button', { name: `Delete ${name}` }).click();
  await row.getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(row).toHaveCount(0);
  await band.getByLabel('Import target file').setInputFiles({
    name: file.suggestedFilename(),
    mimeType: 'application/json',
    buffer: Buffer.from(exported),
  });
  await expect(row).toHaveCount(1);
  // Clean up the shared station.
  const items = (await (await request.get('/api/v1/targets')).json()) as { id: string; name: string }[];
  for (const item of items.filter((target) => target.name === name))
    expect((await request.delete(`/api/v1/targets/${item.id}`)).status()).toBe(204);
});
