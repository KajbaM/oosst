import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';

/**
 * The target print tool (FR-TOOL-001, FR-PAR-010, docs/13 §9). It uses the
 * Reduced distance inputs of this client, and it downloads a PDF and an
 * SVG in true mm.
 */
test.afterEach(async ({ page }) => {
  await page.goto('about:blank');
});

test('FR-TOOL-001 FR-PAR-010 target print exports PDF and SVG', async ({ page }) => {
  await page.goto('/');
  await page.evaluate(() => {
    for (const key of Object.keys(localStorage))
      if (key.startsWith('oosst.v1.view.tools.')) localStorage.removeItem(key);
  });
  await page.goto('/#tools/print');
  const tool = page.getByRole('region', { name: 'Target print' });
  await expect(tool.getByLabel('Style')).toHaveValue('plain_black');
  await expect(tool.locator('[data-output="k"]')).toHaveText('0.5327');
  await expect(tool.locator('[data-warning="actual-size"]')).toBeVisible();
  await expect(tool.locator('[data-warning="ink"]')).toBeVisible();

  const [pdf] = await Promise.all([
    page.waitForEvent('download'),
    tool.getByRole('button', { name: 'Download PDF' }).click(),
  ]);
  expect(pdf.suggestedFilename()).toBe('oosst-target-issf_10m_air_pistol-k0.5327.pdf');
  const pdfText = readFileSync(await pdf.path(), 'latin1');
  expect(pdfText.startsWith('%PDF-1.4')).toBe(true);
  expect(pdfText).toContain('/MediaBox [0 0 595.2756 841.8898]');
  const radius = Number(/% circle [\d.]+ [\d.]+ ([\d.]+) black fill/.exec(pdfText)?.[1]);
  expect((2 * radius).toFixed(2)).toBe('31.70');

  const [svg] = await Promise.all([
    page.waitForEvent('download'),
    tool.getByRole('button', { name: 'Download SVG' }).click(),
  ]);
  const svgText = readFileSync(await svg.path(), 'utf8');
  expect(svgText).toContain('width="210mm" height="297mm" viewBox="0 0 210 297"');
  // The plain black disc: one black disc and no white line or dot.
  expect(svgText.match(/<circle [^>]*fill="#000000"/g)).toHaveLength(1);
  expect(svgText).not.toContain('stroke="#ffffff"');
  expect(svgText).not.toMatch(/<circle [^>]*fill="#ffffff"/);
});
