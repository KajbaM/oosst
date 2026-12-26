import { expect, test, type Page } from '@playwright/test';

/**
 * A page translator, as Chrome has it: it puts each text in a new `font`
 * element, also a later text, and leaves out an element with
 * `translate="no"`. React then changes a text that is not in the page.
 */
async function addTranslator(page: Page) {
  await page.addInitScript(() => {
    const translate = (root: Node) => {
      const texts: Text[] = [];
      const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
      for (let node = walker.nextNode(); node; node = walker.nextNode()) texts.push(node as Text);
      for (const text of texts) {
        const parent = text.parentElement;
        if (!parent?.translate || parent.tagName === 'FONT' || !text.data.trim()) continue;
        const font = document.createElement('font');
        font.textContent = text.data;
        text.replaceWith(font);
      }
    };
    document.addEventListener('DOMContentLoaded', () => {
      translate(document.body);
      new MutationObserver((changes) => {
        for (const change of changes)
          for (const node of change.addedNodes) translate(node.parentNode ?? node);
      }).observe(document.body, { childList: true, subtree: true });
    });
  });
}

const totals = (shots: number, total_int: number, total_tenths: number) => ({
  by_kind: { match: { shots, total_int, total_tenths } },
  phases: [],
  series: [],
  deleted_shots: 0,
  unscored_shots: 0,
  out_of_window_shots: 0,
  rejected: {},
  active_us: 0,
  paused_us: 0,
  issf_conform: false,
});

/**
 * NFR-I18N-005: a translator of the browser does not change the page of the
 * station. A translated value would keep its old number without a sign.
 */
test('NFR-I18N-005 the live values and the views work with a page translator', async ({ page }) => {
  await addTranslator(page);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  const snapshot = {
    session_id: 'translated',
    status: 'running',
    title: 'Translated page',
    target_id: 'issf_10m_air_pistol',
    input_mode: 'simulator',
    elapsed_us: 12_000_000,
    shots: [],
    summary: totals(0, 0, 0),
  };
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: snapshot }));
  let send: (event: object) => void = () => {};
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    send = (event) => socket.send(JSON.stringify(event));
    send({ type: 'state', data: snapshot });
  });
  await page.goto('/');
  const clock = page.locator('.summary-clock');
  const total = page.getByTestId('summary-total');
  await expect(clock).toHaveText('00:12');
  await expect(total).toHaveText('0 / 0.0');
  send({ type: 'state', data: { ...snapshot, elapsed_us: 75_000_000, summary: totals(1, 10, 102) } });
  await expect(clock).toHaveText('01:15');
  await expect(total).toHaveText('10 / 10.2');
  for (const view of ['History', 'Tools', 'Settings', 'Diagnostics', 'Live']) {
    await page.getByRole('tab', { name: view, exact: true }).click();
    await expect(page.locator('.view-error')).toHaveCount(0);
  }
  expect(errors).toEqual([]);
  // The user guide stays translatable: it has no live values.
  await page.goto('/help/');
  await expect(page.locator('h1 font')).toHaveCount(1);
});
