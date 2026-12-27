/// <reference types="node" />
import { expect, test } from '@playwright/test';
import { FIXTURE_SHOTS, FIXTURE_TITLE, FIXTURE_TOTAL_INT, mockFixtureSession } from './historyFixture';

/**
 * The switch between decimal and integer scores (FR-SCO-010, docs/13 §1.3).
 * The history API is mocked, so the test never changes the shared station
 * library.
 */

test('FR-SCO-010 one switch: History shows whole points everywhere', async ({ page }) => {
  await mockFixtureSession(page);
  await page.goto('/');
  // The switch of the Live view.
  await page.getByRole('button', { name: 'Integer scores' }).click();
  await page.getByRole('tab', { name: 'History' }).click();
  const integer = page.getByRole('button', { name: 'Integer scores' });
  const decimal = page.getByRole('button', { name: 'Decimal scores' });
  await expect(integer).toHaveAttribute('aria-pressed', 'true');
  const total = String(FIXTURE_TOTAL_INT);
  const line = page.locator('.history-session').filter({ hasText: FIXTURE_TITLE });
  await expect(line).toContainText(`${FIXTURE_SHOTS} shots · ${total} ·`);
  await line.click();

  const stats = page.getByRole('region', { name: 'Session statistics dashboard' });
  // The rows with both values do not change; the best shot is a whole 10.
  await expect(stats.locator('[data-info="total"] dd')).toHaveText(`1219.4 / ${total}`);
  await expect(stats.locator('[data-info="best"] dd')).toHaveText(/^10 #/);
  const series = stats.getByRole('table', { name: 'Series statistics' });
  await expect(series.getByRole('columnheader', { name: 'Int', exact: true })).toHaveCount(0);
  const totals = series.locator('tbody tr td:nth-child(3)');
  await expect(totals).toHaveCount(13);
  const values = (await totals.allTextContents()).map(Number);
  expect(values.every(Number.isInteger)).toBe(true);
  expect(values.reduce((sum, value) => sum + value, 0)).toBe(FIXTURE_TOTAL_INT);

  await decimal.click();
  await expect(line).toContainText(`${FIXTURE_SHOTS} shots · 1219.4 ·`);
  await expect(stats.locator('[data-info="best"] dd')).toHaveText(/^\d+\.\d #/);
  await expect(series.getByRole('columnheader', { name: 'Int', exact: true })).toHaveCount(1);
  await expect(totals.first()).toHaveText(/^\d+\.\d$/);
});
