import { Buffer } from 'node:buffer';
import { randomUUID } from 'node:crypto';
import { readFileSync } from 'node:fs';
import type { APIRequestContext, Page } from '@playwright/test';
import { expect, test } from '@playwright/test';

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
  await page.getByRole('tab', { name: 'Settings' }).click();
}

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

// FR-SET-007: Settings → Targets lists the built-in targets with a
// rendered preview and has no editor control (FR-SCO-008 is M8).
test('FR-SET-007 targets page lists built-in targets read-only', async ({ page, request }) => {
  const targets = (await (await request.get('/api/v1/targets')).json()) as { id: string; name: string }[];
  expect(targets.length).toBeGreaterThan(0);
  await openSettings(page);
  const band = page.locator('section.target-library');
  await expect(band.getByRole('heading', { name: 'Targets' })).toBeVisible();
  const list = band.getByRole('list', { name: 'Built-in targets' });
  await expect(list.getByRole('listitem')).toHaveCount(targets.length);
  for (const target of targets) {
    const row = list.getByRole('listitem').filter({ hasText: target.name });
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
  // No editor control: the section has no buttons and no inputs.
  await expect(band.getByRole('button')).toHaveCount(0);
  await expect(band.locator('input, select, textarea')).toHaveCount(0);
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
  await page.getByRole('tab', { name: 'Settings' }).click();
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
