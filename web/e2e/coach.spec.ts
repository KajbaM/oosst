import { expect, test, type Page } from '@playwright/test';

/**
 * The Coach view (FR-COACH-001, docs/13 §5.2). The session and the stream
 * are mocked, so these tests never change the shared station session.
 * The layout is a per-client view setting (`oosst.v1.view.coach.layout`).
 */
const shot = (number: number, x_mm: number, y_mm: number, score_tenths: number) => ({
  id: number - 1,
  number,
  display_number: number,
  t_us: number * 2_000_000,
  x_mm,
  y_mm,
  score_int: Math.floor(score_tenths / 10),
  score_tenths,
  inner_ten: false,
  kind: 'match',
  status: 'valid',
});

const snapshot = {
  session_id: 'coach-fixture',
  status: 'running',
  title: 'Coach fixture',
  target_id: 'issf_10m_air_pistol',
  input_mode: 'simulator',
  elapsed_us: 7_000_000,
  shots: [shot(1, 2.5, -1.5, 104), shot(2, -6, 4, 97), shot(3, 0.5, 0.5, 108)],
  actions: { undo: true },
};

const OWNER = ['session.pause', 'session.end', 'shot.undo', 'shot.delete', 'shot.exclude', 'sim.shot'];

async function mockStation(
  page: Page,
  role: 'owner' | 'viewer',
  permissions: string[],
  onSocket: (send: (event: object) => void) => void = () => {},
) {
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: snapshot }));
  await page.route('**/api/v1/history/sessions/**', (route) =>
    route.fulfill({ json: { control_ms: 1000, definitions: [], rows: [] } }),
  );
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    socket.onMessage((message) => {
      const hello = JSON.parse(String(message)) as { type: string };
      if (hello.type !== 'hello') return;
      socket.send(
        JSON.stringify({
          type: 'welcome',
          data: {
            epoch: 'coach-e2e',
            channels: {},
            role,
            permissions,
            station: { id: null, name: 'Lane C' },
          },
        }),
      );
      socket.send(JSON.stringify({ type: 'state', data: snapshot }));
      onSocket((event) => socket.send(JSON.stringify(event)));
    });
  });
}

const panelOrder = (page: Page) =>
  page
    .locator('.coach-panel')
    .evaluateAll((panels) => panels.map((panel) => (panel as HTMLElement).dataset.panel));

async function openCoach(page: Page) {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/coach');
  await expect(page.getByRole('tab', { name: 'Coach' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.locator('[data-panel="session"]').getByText('Coach fixture')).toBeVisible();
}

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await page.goto('about:blank');
});

test('FR-COACH-001 coach layout presets and per-client layout', async ({ page, browser }) => {
  await mockStation(page, 'owner', OWNER);
  await openCoach(page);

  // The first open uses the Tablet preset: no composite panel.
  const preset = page.getByLabel('Layout preset');
  await expect(preset).toHaveValue('tablet');
  expect(await panelOrder(page)).toEqual(['session', 'target', 'shots', 'stats']);
  await expect(page.locator('.coach-grid')).toHaveClass(/preset-tablet/);

  // The panels use the Live view components with the same values.
  const coachRows = await page
    .locator('[data-panel="shots"]')
    .getByRole('table', { name: 'Shot list' })
    .locator('tbody tr')
    .allTextContents();
  expect(coachRows).toHaveLength(3);
  expect(coachRows.join(' ')).toContain('10.8');
  await expect(page.locator('[data-panel="target"] canvas.target-canvas')).toBeVisible();
  await expect(
    page.locator('[data-panel="stats"]').getByRole('figure', { name: 'Score trend' }),
  ).toBeVisible();
  await expect(
    page.locator('[data-panel="session"]').getByRole('button', { name: 'Pause session' }),
  ).toBeVisible();
  await page.getByRole('tab', { name: 'Live' }).click();
  await expect(page).toHaveURL(/\/$/);
  const liveRows = page.getByRole('table', { name: 'Shot list' }).locator('tbody tr');
  expect(await liveRows.allTextContents()).toEqual(coachRows);
  await page.getByRole('tab', { name: 'Coach' }).click();
  await expect(page).toHaveURL(/\/coach$/);

  // The Wide preset shows the composite and has three columns.
  await preset.selectOption('wide');
  expect(await panelOrder(page)).toEqual(['session', 'target', 'composite', 'stats', 'shots']);
  await expect(page.locator('.coach-grid')).toHaveClass(/preset-wide/);
  await expect(page.locator('[data-panel="composite"]').getByLabel('Composite scope')).toBeVisible();

  // Hide, show and move panels.
  await page.getByText('Edit layout').click();
  const editor = page.getByRole('group', { name: 'Panels' });
  await editor.getByLabel('Show Statistics').uncheck();
  expect(await panelOrder(page)).toEqual(['session', 'target', 'composite', 'shots']);
  await editor.getByRole('button', { name: 'Move Shot table up' }).click();
  await editor.getByRole('button', { name: 'Move Shot table up' }).click();
  await editor.getByRole('button', { name: 'Move Live target down' }).click();
  expect(await panelOrder(page)).toEqual(['session', 'shots', 'target', 'composite']);
  await editor.getByLabel('Show Composite').uncheck();
  await editor.getByLabel('Show Composite').check();
  await expect(editor.getByRole('button', { name: 'Move Session controls up' })).toBeDisabled();

  // A reload keeps the layout of this client.
  await page.reload();
  await expect(page.locator('[data-panel="session"]').getByText('Coach fixture')).toBeVisible();
  await expect(preset).toHaveValue('wide');
  expect(await panelOrder(page)).toEqual(['session', 'shots', 'target', 'composite']);
  const stored = await page.evaluate(() => localStorage.getItem('oosst.v1.view.coach.layout'));
  expect(JSON.parse(stored ?? 'null')).toMatchObject({ preset: 'wide' });

  // A second client keeps its own layout.
  const other = await browser.newContext();
  const second = await other.newPage();
  try {
    await mockStation(second, 'owner', OWNER);
    await openCoach(second);
    await expect(second.getByLabel('Layout preset')).toHaveValue('tablet');
    expect(await panelOrder(second)).toEqual(['session', 'target', 'shots', 'stats']);
    await second.getByText('Edit layout').click();
    await second.getByRole('group', { name: 'Panels' }).getByLabel('Show Live target').uncheck();
    expect(await panelOrder(second)).toEqual(['session', 'shots', 'stats']);
  } finally {
    await second.unrouteAll({ behavior: 'ignoreErrors' });
    await other.close();
  }
  await page.reload();
  await expect(page.locator('[data-panel="session"]').getByText('Coach fixture')).toBeVisible();
  expect(await panelOrder(page)).toEqual(['session', 'shots', 'target', 'composite']);

  // Selecting a preset again gives its layout.
  await preset.selectOption('tablet');
  expect(await panelOrder(page)).toEqual(['session', 'target', 'shots', 'stats']);
});

test('FR-COACH-001 viewer sees the Coach view without session controls', async ({ page }) => {
  await mockStation(page, 'viewer', []);
  await openCoach(page);
  const session = page.locator('[data-panel="session"]');
  await expect(session.getByRole('button')).toHaveCount(0);
  await expect(
    page.locator('[data-panel="shots"]').getByRole('button', { name: /Exclude|Delete/ }),
  ).toHaveCount(0);
  // The layout is a view setting of this client, so a viewer can change it.
  await page.getByLabel('Layout preset').selectOption('wide');
  expect(await panelOrder(page)).toEqual(['session', 'target', 'composite', 'stats', 'shots']);
});

test('FR-COACH-004 live graphs panel shows the ring reference lines', async ({ page }) => {
  let send: (event: object) => void = () => {};
  await mockStation(page, 'owner', OWNER, (socketSend) => (send = socketSend));
  await page.goto('/');
  await page.evaluate(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await openCoach(page);
  await page.getByText('Edit layout').click();
  await page.getByRole('group', { name: 'Panels' }).getByLabel('Show Live graphs').check();
  const panel = page.locator('[data-panel="graphs"]');
  // The panel draws only while it is on the screen.
  await panel.scrollIntoViewIfNeeded();
  const graphs = panel.getByRole('region', { name: 'Live distance and speed graphs' });
  await expect(graphs).toBeVisible();

  // The 10-ring and 9-ring lines come from the target definition and the
  // projectile: 11.5 / 2 + 4.5 / 2 = 8.0 mm and 27.5 / 2 + 4.5 / 2 = 16.0 mm.
  const references = graphs.getByRole('list', { name: 'Ring reference lines' }).getByRole('listitem');
  await expect(references).toHaveText(['10 ring 8.0 mm', '9 ring 16.0 mm']);
  await expect(references.first()).toHaveAttribute('data-distance-mm', '8');
  await expect(references.last()).toHaveAttribute('data-distance-mm', '16');

  // 1.2 s of aim at (3, 0) mm, 100 Hz, after the last shot of the fixture.
  for (let index = 0; index <= 120; index += 1)
    send({ type: 'aim', seq: index + 1, t_us: 7_000_000 + index * 10_000, data: { x_mm: 3, y_mm: 0 } });
  await expect(graphs).not.toHaveAttribute('data-graph-points', '0');
  await expect(graphs.locator('.live-plot')).toHaveCount(2);

  // A new shot marks the shot time: the graphs show the shot at 0.
  send({
    type: 'shot',
    seq: 1,
    t_us: 8_300_000,
    data: { ...shot(4, 3, 0, 105), t_us: 8_300_000 },
  });
  await expect(graphs).toContainText('LAST SHOT · 0 = SHOT');
});
