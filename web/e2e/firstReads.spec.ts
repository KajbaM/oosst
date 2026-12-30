import { expect, test } from '@playwright/test';

/**
 * NFR-USA-010: a failed read at the start of the page starts again. The
 * session and the stream are mocked, so the shared station does not change.
 */

const state = {
  session_id: 'first-reads',
  status: 'running',
  title: 'First reads',
  target_id: 'issf_10m_air_rifle',
  input_mode: 'simulator',
  elapsed_us: 0,
  shots: [],
};

test('nfr_usa_010_the_target_shows_after_failed_first_reads', async ({ page }) => {
  let failures = 2;
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: state }));
  await page.route('**/api/v1/history/sessions/**', (route) =>
    route.fulfill({ json: { control_ms: 1000, definitions: [], rows: [] } }),
  );
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    socket.send(JSON.stringify({ type: 'state', data: state }));
  });
  // The list of the targets never comes; the face comes with the third read.
  await page.route('**/api/v1/targets', (route) => route.abort());
  await page.route('**/api/v1/targets/issf_10m_air_rifle', (route) =>
    failures-- > 0 ? route.abort() : route.continue(),
  );
  await page.goto('/');
  await expect(page.locator('.session-meta')).toContainText('issf_10m_air_rifle');
  await expect(page.getByText(/The target face is not available/).first()).toBeVisible();
  await expect(page.locator('canvas.target-canvas')).toHaveAttribute('data-target-id', 'issf_10m_air_rifle', {
    timeout: 15_000,
  });
  await expect(page.locator('.session-meta')).toContainText('Air Rifle');
});
