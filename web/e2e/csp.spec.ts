import { expect, test } from '@playwright/test';

/**
 * NFR-SEC-003: the station answers with a strict Content-Security-Policy,
 * and no view breaks it (the UI, the WASM core, the charts and the help).
 */
test('NFR-SEC-003 strict CSP header and no violation in any view', async ({ page }) => {
  const violations: string[] = [];
  page.on('console', (message) => {
    if (message.type() === 'error' && message.text().includes('Content Security Policy'))
      violations.push(message.text());
  });
  await page.addInitScript(() => {
    document.addEventListener('securitypolicyviolation', (event) => {
      console.error(`Content Security Policy violation: ${event.violatedDirective} ${event.blockedURI}`);
    });
  });
  const answer = await page.goto('/');
  const csp = answer?.headers()['content-security-policy'] ?? '';
  expect(csp).toContain("default-src 'self'");
  expect(csp).toContain("object-src 'none'");
  expect(answer?.headers()['x-content-type-options']).toBe('nosniff');
  // The WASM core loads under the policy.
  await expect(page.locator('html')).toHaveAttribute('data-core-version', /\d/);
  for (const view of ['Live', 'Coach', 'Settings', 'History', 'Tools', 'Diagnostics']) {
    await page.getByRole('tab', { name: view, exact: true }).click();
    await page.waitForTimeout(400);
  }
  await page.goto('/help/index.html');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('OOSST user guide');
  expect(violations).toEqual([]);
});
