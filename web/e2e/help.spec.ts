import { expect, test } from '@playwright/test';
import { openSettings } from './settingsNav';

/**
 * Offline help (NFR-USA-008). The station serves the user guide from the
 * binary at `/help/`; each view has a Help link to its page.
 */
test('NFR-USA-008 NFR-SEC-002 Help opens the calibration page of the offline guide from the Calibration view', async ({
  page,
}) => {
  await page.goto('/');
  await openSettings(page, 'Calibration');
  const [help] = await Promise.all([
    page.waitForEvent('popup'),
    page.getByRole('link', { name: 'Help: calibration' }).click(),
  ]);
  await expect(help).toHaveURL(/\/help\/setup\/calibration\.html$/);
  await expect(help.getByRole('heading', { level: 1 })).toHaveText('Calibrate the camera to the target');
  // The links of the guide work offline.
  await help.getByRole('link', { name: 'OOSST help' }).click();
  await expect(help.getByRole('heading', { level: 1 })).toHaveText('OOSST user guide');
  // The top bar Help link follows the view.
  await expect(page.locator('.topbar .help-link')).toHaveAttribute('href', '/help/use/settings.html');
  await page.getByRole('tab', { name: 'History' }).click();
  await expect(page.locator('.topbar .help-link')).toHaveAttribute(
    'href',
    '/help/use/history-and-replay.html',
  );
  await page.getByRole('tab', { name: 'Tools' }).click();
  await expect(page.locator('.topbar .help-link')).toHaveAttribute('href', '/help/use/tools.html');
  await page.getByRole('tab', { name: 'Diagnostics' }).click();
  await expect(page.locator('.topbar .help-link')).toHaveAttribute('href', '/help/use/diagnostics.html');
});
