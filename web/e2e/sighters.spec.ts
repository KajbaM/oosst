import { expect, test, type APIRequestContext, type Locator } from '@playwright/test';

// The sighter default of free training (FR-SES-005) and the sighter mark on
// the target (FR-LIVE-010). The test stations switch the setting off
// (`appSettings.ts`), so these tests remove that change and set it again.

interface Snapshot {
  session_id: string;
  shot_kind?: string;
  shots: { number: number; kind: string }[];
}

const snapshot = async (request: APIRequestContext) =>
  (await (await request.get('/api/v1/session')).json()) as Snapshot;

async function action(request: APIRequestContext, name: string, args: Record<string, unknown> = {}) {
  const response = await request.post('/api/v1/session/action', { data: { name, args } });
  expect(response.ok(), await response.text()).toBe(true);
}

/** `null` removes the change, so the default of the station applies. */
async function startWithSighters(request: APIRequestContext, value: boolean | null) {
  const response = await request.patch('/api/v1/settings/app', {
    data: { session: { start_with_sighters: value } },
  });
  expect(response.ok(), await response.text()).toBe(true);
}

async function startFreeTraining(request: APIRequestContext, title: string) {
  await request.post('/api/v1/session/action', { data: { name: 'session.end' } });
  const created = await request.post('/api/v1/session', {
    data: { title, target_id: 'issf_10m_air_pistol', input_mode: 'simulator', preset: 'free_training' },
  });
  expect(created.ok(), await created.text()).toBe(true);
}

/** Simulated shots until one of the kind exists. */
async function shotOf(request: APIRequestContext, kind: string) {
  await expect
    .poll(
      async () => {
        await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
        return (await snapshot(request)).shots.some((shot) => shot.kind === kind);
      },
      { timeout: 60_000, intervals: [250] },
    )
    .toBe(true);
}

/** The brightness (0 to 255) of the view near the top right corner. */
const corner = (canvas: Locator) =>
  canvas.evaluate((element: HTMLCanvasElement) => {
    const size = element.width;
    const [r, g, b] = element
      .getContext('2d')!
      .getImageData(Math.round(size * 0.98), Math.round(size * 0.02), 1, 1).data;
    return (r + g + b) / 3;
  });

test.beforeEach(({ request }) => startWithSighters(request, null));
test.afterEach(async ({ request }) => {
  await request.post('/api/v1/session/action', { data: { name: 'session.end' } });
  await startWithSighters(request, false);
});

test('FR-SES-005 FR-LIVE-010 free training starts with sighters and the target shows the mark', async ({
  page,
  request,
}) => {
  test.setTimeout(150_000);
  await startFreeTraining(request, 'Sighters first');
  await page.goto('/');
  const canvas = page.locator('canvas.target-canvas');
  await expect(canvas).toHaveAttribute('data-sighter', 'true');
  await expect(canvas).toHaveAccessibleName(/sighter/i);
  // The corner of the view is on the paper: the mark is dark.
  await expect.poll(() => corner(canvas)).toBeLessThan(80);
  await shotOf(request, 'sighter');
  expect((await snapshot(request)).shots[0].kind).toBe('sighter');

  // The corner of the largest zoom is on the black: the mark is light.
  const zoomIn = page.getByRole('button', { name: 'Zoom in', exact: true });
  for (let step = 0; step < 20 && (await zoomIn.isEnabled()); step += 1) await zoomIn.click();
  await expect.poll(() => corner(canvas)).toBeGreaterThan(150);

  await page.getByRole('button', { name: 'Sighters on' }).click();
  await expect(canvas).toHaveAttribute('data-sighter', 'false');
  await expect.poll(() => corner(canvas)).toBeLessThan(80);
  await shotOf(request, 'practice');
  await action(request, 'session.end');

  // History shows the mark for a sighter only.
  await page.getByRole('button', { name: 'Close summary' }).click();
  // The top bar has the shot count of the session bar, without the sighters (FR-UI-007).
  const count = await page.getByTestId('summary-shots').textContent();
  await page.getByRole('tab', { name: 'History' }).click();
  await expect(page.getByLabel('Session status')).toHaveText(new RegExp(` · ${count} sh$`));
  await page
    .getByRole('button', { name: /Sighters first/ })
    .first()
    .click();
  const table = page.locator('.history-analysis table[aria-label="Shot table"]');
  await table.getByRole('button', { name: 'Replay shot S1', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-sighter', 'true');
  await table.getByRole('button', { name: 'Replay shot 1', exact: true }).click();
  await expect(canvas).toHaveAttribute('data-sighter', 'false');
});

test('FR-SES-005 an ended session shows no sighter badge and no sighter button', async ({
  page,
  request,
}) => {
  await startFreeTraining(request, 'Ended with sighters');
  await page.goto('/');
  const badge = page.locator('.mode-flag', { hasText: /sighters/i });
  await expect(badge).toBeVisible();
  await expect(page.getByRole('button', { name: 'Sighters on' })).toBeVisible();
  await action(request, 'session.end');
  await expect(badge).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Sighters on' })).toHaveCount(0);
});

test('FR-SES-005 the setting starts free training without sighters', async ({ page, request }) => {
  await startWithSighters(request, false);
  await startFreeTraining(request, 'No sighters');
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Sighters off' })).toBeVisible();
  await expect(page.locator('canvas.target-canvas')).toHaveAttribute('data-sighter', 'false');
  expect((await snapshot(request)).shot_kind).toBe('practice');
});
