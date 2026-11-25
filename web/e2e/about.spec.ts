import { expect, test } from '@playwright/test';

/**
 * FR-SET-010, FR-DATA-008: the Diagnostics view shows the About data with
 * the licence and the source (AGPL-3.0-or-later §13), and the owner
 * downloads the diagnostics bundle.
 */
test('FR-SET-010 FR-DATA-008 about, licence and the diagnostics bundle', async ({ page, request }) => {
  const about = (await (await request.get('/api/v1/about')).json()) as {
    version: string;
    repository: string | null;
  };
  await page.goto('/');
  await page.getByRole('tab', { name: 'Diagnostics' }).click();
  const section = page.getByRole('region', { name: 'About' });
  await expect(section.locator('[data-field="version"]')).toHaveText(about.version);
  const licence = section.locator('[data-field="license"]').getByRole('link');
  await expect(licence).toHaveText('AGPL-3.0-or-later');
  await expect(licence).toHaveAttribute('href', '/api/v1/about/license');
  const source = section.locator('[data-field="source"]');
  if (about.repository) await expect(source.getByRole('link')).toHaveAttribute('href', about.repository);
  else
    await expect(source).toHaveText('Ask the operator of this station for the source code of this version.');
  const licenceText = await (await request.get('/api/v1/about/license')).text();
  expect(licenceText).toContain('GNU AFFERO GENERAL PUBLIC LICENSE');

  const download = page.waitForEvent('download');
  await page.getByRole('link', { name: 'Download diagnostics bundle' }).click();
  const file = await download;
  expect(file.suggestedFilename()).toBe('oosst-diagnostics.json');
  const path = await file.path();
  const { readFileSync } = await import('node:fs');
  const bundle = JSON.parse(readFileSync(path, 'utf8')) as { schema: string; about: { license: string } };
  expect(bundle.schema).toBe('oosst.diagnostics_bundle.v1');
  expect(bundle.about.license).toBe('AGPL-3.0-or-later');
});
