import { expect, test } from '@playwright/test';

/**
 * FR-TOOL-005 (docs/19 §7): the latency test shows a disc that jumps between
 * two positions every 500 ms, and the latencies that the station and the
 * browser measure.
 */
test('FR-TOOL-005 the latency test disc jumps every 500 ms until stopped', async ({ page }) => {
  await page.goto('/#tools/latency');
  const panel = page.getByRole('region', { name: 'Latency test' });
  await expect(panel).toBeVisible();
  const stage = panel.getByRole('img', { name: 'Jumping disc for the camera' });
  await expect(stage).toHaveAttribute('data-position', 'left');
  await panel.getByRole('button', { name: 'Start' }).click();
  await expect(stage).toHaveAttribute('data-position', 'right', { timeout: 1500 });
  await expect(stage).toHaveAttribute('data-position', 'left', { timeout: 1500 });
  await panel.getByRole('button', { name: 'Stop' }).click();
  const jumps = Number(await stage.getAttribute('data-jumps'));
  expect(jumps).toBeGreaterThanOrEqual(2);
  await page.waitForTimeout(1200);
  expect(Number(await stage.getAttribute('data-jumps'))).toBe(jumps);
  await expect(panel.locator('[data-field="capture"]')).toHaveText(/^(--|\d+ ms)$/);
  await expect(panel.locator('[data-field="browser"]')).toHaveText(/^(--|\d+ \/ \d+ ms)$/);
});
