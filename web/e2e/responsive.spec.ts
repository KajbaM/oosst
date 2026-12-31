import {
  expect,
  test,
  type Browser,
  type BrowserContext,
  type CDPSession,
  type Page,
} from '@playwright/test';
import { openFixtureSession } from './historyFixture';
import { noHorizontalScroll, smallTargets, zoomingFields } from './layoutChecks';

/**
 * Responsive layouts (FR-UI-007, docs/13 §11). The session and the stream
 * are mocked, so these tests never change the shared station session.
 * The touch tests use a context with touch on: then `(pointer: coarse)`
 * applies, and each touch control must be at least 44 px.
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
  session_id: 'responsive-fixture',
  status: 'running',
  title: 'Responsive fixture',
  target_id: 'issf_10m_air_pistol',
  input_mode: 'simulator',
  elapsed_us: 7_000_000,
  shots: [shot(1, 2.5, -1.5, 104), shot(2, -6, 4, 97), shot(3, 0.5, 0.5, 108)],
  actions: { undo: true },
};

const OWNER = [
  'detector.set',
  'session.pause',
  'session.end',
  'shot.undo',
  'shot.delete',
  'shot.restore',
  'shot.exclude',
  'shot.promote',
  'shot.set_kind',
  'sim.shot',
  'annotation.add',
  'annotation.edit',
  'annotation.delete',
  'calib.nudge',
  'calib.mpi_zero',
];

async function mockStation(
  page: Page,
  role: 'owner' | 'viewer',
  permissions: string[],
  state: object = snapshot,
) {
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: state }));
  await page.route('**/api/v1/history/sessions/**', (route) =>
    route.fulfill({ json: { control_ms: 1000, definitions: [], rows: [] } }),
  );
  // The shared station can have sessions of other tests. The mock above does
  // not give their details, so History has no session to open.
  await page.route('**/api/v1/history/sessions', (route) => route.fulfill({ json: [] }));
  await page.route(`**/api/v1/sessions/${snapshot.session_id}/annotations`, (route) =>
    route.fulfill({ json: [] }),
  );
  // The layout fixture does not depend on the history errors that earlier
  // tests leave on the shared station: they add a storage banner.
  await page.route('**/api/v1/diagnostics', async (route) => {
    const response = await route.fetch();
    const doc = (await response.json()) as { history?: { errors?: number; last_error?: string | null } };
    if (doc.history) {
      doc.history.errors = 0;
      doc.history.last_error = null;
    }
    await route.fulfill({ response, json: doc });
  });
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    socket.onMessage((message) => {
      const hello = JSON.parse(String(message)) as { type: string };
      if (hello.type !== 'hello') return;
      socket.send(
        JSON.stringify({
          type: 'welcome',
          data: {
            epoch: 'responsive-e2e',
            channels: {},
            role,
            permissions,
            station: { id: null, name: 'Lane R' },
          },
        }),
      );
      socket.send(JSON.stringify({ type: 'state', data: state }));
    });
  });
}

/** Opens a page in a new touch context with the given viewport. */
async function touchPage(browser: Browser, viewport: { width: number; height: number }, isMobile = true) {
  const context = await browser.newContext({ viewport, hasTouch: true, isMobile });
  const page = await context.newPage();
  return { context, page };
}

async function close(context: BrowserContext, page: Page) {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await page.goto('about:blank');
  await context.close();
}

async function openCoach(page: Page) {
  await page.goto('/');
  await page.evaluate(() => {
    localStorage.setItem('oosst.v1.view.live.auto_replay', 'false');
    localStorage.removeItem('oosst.v1.view.coach.layout');
  });
  await page.goto('/coach');
  await expect(page.getByRole('tab', { name: 'Coach' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.locator('[data-panel="session"]').getByText('Responsive fixture')).toBeVisible();
}

/**
 * The elements that go past the right edge of the viewport. An element in
 * a scroll container that is in the viewport is not on this list.
 */
const wideElements = (page: Page, width: number) =>
  page.evaluate((width) => {
    const clipped = (element: Element) => {
      for (let parent = element.parentElement; parent; parent = parent.parentElement)
        if (getComputedStyle(parent).overflowX !== 'visible')
          return parent.getBoundingClientRect().right <= width + 1;
      return false;
    };
    const wide: string[] = [];
    for (const element of document.querySelectorAll('main *')) {
      const box = element.getBoundingClientRect();
      if (box.right > width + 1 && box.width > 0 && element.checkVisibility() && !clipped(element))
        wide.push(
          `${element.tagName.toLowerCase()}.${element.getAttribute('class') ?? ''} ${Math.round(box.right)}`,
        );
    }
    return wide.slice(0, 8);
  }, width);

const TABLETS = [
  { width: 1024, height: 768 },
  { width: 768, height: 1024 },
  { width: 1180, height: 820 },
  { width: 820, height: 1180 },
];

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await page.goto('about:blank');
});

test('FR-UI-007 the pairing page has 44 px targets', async ({ browser }) => {
  const { context, page } = await touchPage(browser, { width: 390, height: 844 });
  try {
    await page.goto('/pair');
    await expect(page.locator('main').getByRole('button').first()).toBeVisible();
    expect(await smallTargets(page, 'main')).toEqual([]);
    expect(await noHorizontalScroll(page, 390)).toBe(true);
  } finally {
    await close(context, page);
  }
});

test('FR-UI-007 NFR-USA-006 tablet coach layout without horizontal scroll and with 44 px targets', async ({
  browser,
}, testInfo) => {
  test.setTimeout(90_000);
  for (const viewport of TABLETS) {
    const { context, page } = await touchPage(browser, viewport);
    try {
      await mockStation(page, 'owner', OWNER);
      // The Coach view offers its sensor panel only on a station that can
      // connect a sensor (FR-SEN-009).
      await page.route('**/api/v1/devices/sensors', (route) =>
        route.fulfill({ json: { enabled: true, transports: ['simulator'] } }),
      );
      await openCoach(page);
      expect(await page.evaluate(() => matchMedia('(pointer: coarse)').matches)).toBe(true);
      // Show each panel of the layout.
      await page.getByText('Edit layout').click();
      const editor = page.getByRole('group', { name: 'Panels' });
      for (const box of await editor.getByRole('checkbox').all()) await box.check();
      await expect(page.locator('.coach-panel')).toHaveCount(12);
      // Open the shot drawer.
      const row = page.locator('[data-panel="shots"] tbody tr[data-number="3"]');
      // The middle of a narrow row can be a row button: tap the first cell.
      await row.locator('td').first().click();
      await expect(row).toHaveAttribute('aria-selected', 'true');
      const drawer = page.locator('aside.shot-drawer');
      await expect(drawer).toBeVisible();
      const label = `${viewport.width}×${viewport.height}`;

      expect.soft(await noHorizontalScroll(page, viewport.width), label).toBe(true);
      expect.soft(await wideElements(page, viewport.width), label).toEqual([]);
      // Each panel is in the viewport width, and the target panel fits the viewport height.
      const width = viewport.width;
      for (const panel of await page.locator('.coach-panel').all()) {
        const box = (await panel.boundingBox())!;
        expect.soft(box.x, `${label} ${await panel.getAttribute('data-panel')}`).toBeGreaterThanOrEqual(0);
        expect
          .soft(box.x + box.width, `${label} ${await panel.getAttribute('data-panel')}`)
          .toBeLessThanOrEqual(width);
      }
      const target = (await page.locator('[data-panel="target"]').boundingBox())!;
      expect.soft(target.height, `${label} target height`).toBeLessThanOrEqual(viewport.height);
      // The drawer is on the screen when the user selects a shot. A wide
      // screen shows it as a sticky column beside the grid.
      await drawer.evaluate((element) => window.scrollBy(0, element.getBoundingClientRect().top - 10));
      const sheet = (await drawer.boundingBox())!;
      expect.soft(sheet.x, `${label} drawer`).toBeGreaterThanOrEqual(0);
      expect.soft(sheet.x + sheet.width, `${label} drawer`).toBeLessThanOrEqual(width);
      expect.soft(sheet.y, `${label} drawer`).toBeGreaterThanOrEqual(0);
      expect.soft(sheet.y + sheet.height, `${label} drawer`).toBeLessThanOrEqual(viewport.height);
      // Each touch control is at least 44 px.
      expect.soft(await smallTargets(page, 'main.app-shell'), label).toEqual([]);
      // A full-page screenshot turns off the touch emulation, so it comes last.
      await page.screenshot({ path: testInfo.outputPath(`coach-${label}.png`), fullPage: true });
    } finally {
      await close(context, page);
    }
  }
});

/** Sends one touch event with the given points (CSS px) through CDP. */
async function touch(cdp: CDPSession, type: string, points: { x: number; y: number }[]) {
  await cdp.send('Input.dispatchTouchEvent', {
    type,
    touchPoints: points.map((point, id) => ({ ...point, id, radiusX: 1, radiusY: 1, force: 1 })),
  });
}

test('FR-UI-007 pinch zoom on the live target', async ({ browser }) => {
  const { context, page } = await touchPage(browser, { width: 1024, height: 768 });
  try {
    await mockStation(page, 'owner', OWNER);
    await openCoach(page);
    const canvas = page.locator('[data-panel="target"] canvas.target-canvas');
    await canvas.scrollIntoViewIfNeeded();
    const fitMode = await canvas.getAttribute('data-zoom-mode');
    const fitZoom = Number(await canvas.getAttribute('data-zoom'));
    expect(fitMode).not.toBe('manual');
    const box = (await canvas.boundingBox())!;
    const cx = box.x + box.width / 2;
    const cy = box.y + box.height / 2;
    const cdp = await context.newCDPSession(page);

    // Two fingers move apart from 80 px to 200 px: the zoom is 2.5 times larger.
    await touch(cdp, 'touchStart', [
      { x: cx - 40, y: cy },
      { x: cx + 40, y: cy },
    ]);
    for (let step = 1; step <= 6; step++)
      await touch(cdp, 'touchMove', [
        { x: cx - 40 - step * 10, y: cy },
        { x: cx + 40 + step * 10, y: cy },
      ]);
    await touch(cdp, 'touchEnd', []);
    await expect(canvas).toHaveAttribute('data-zoom-mode', 'manual');
    expect(Number(await canvas.getAttribute('data-zoom'))).toBeCloseTo(fitZoom * 2.5, 1);

    // Two fingers move together by 60 px: the target pans by the same distance.
    const panX = Number(await canvas.getAttribute('data-pan-x'));
    await touch(cdp, 'touchStart', [
      { x: cx - 50, y: cy },
      { x: cx + 50, y: cy },
    ]);
    for (let step = 1; step <= 6; step++)
      await touch(cdp, 'touchMove', [
        { x: cx - 50 + step * 10, y: cy },
        { x: cx + 50 + step * 10, y: cy },
      ]);
    await touch(cdp, 'touchEnd', []);
    const logical = 800 / box.width;
    await expect
      .poll(async () => Number(await canvas.getAttribute('data-pan-x')) - panX)
      .toBeCloseTo(60 * logical, 0);
    expect(Number(await canvas.getAttribute('data-zoom'))).toBeCloseTo(fitZoom * 2.5, 1);

    // A double tap resets the zoom and the pan, also on a ring.
    for (let tap = 0; tap < 2; tap++) {
      await touch(cdp, 'touchStart', [{ x: cx, y: cy }]);
      await touch(cdp, 'touchEnd', []);
    }
    await expect(canvas).toHaveAttribute('data-zoom-mode', fitMode!);
    await expect(canvas).toHaveAttribute('data-pan-x', '0');
    await expect(canvas).toHaveAttribute('data-pan-y', '0');
    expect(Number(await canvas.getAttribute('data-zoom'))).toBeCloseTo(fitZoom, 3);
  } finally {
    await close(context, page);
  }
});

test('FR-UI-007 the top bar keeps one row on a laptop with a running session', async ({ page }) => {
  await mockStation(page, 'owner', OWNER);
  await page.setViewportSize({ width: 1366, height: 768 });
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Responsive fixture', exact: true })).toBeVisible();
  const bar = page.locator('.topbar');
  // The owner has all six views.
  await expect(bar.getByRole('tab')).toHaveCount(6);
  const height = async () => (await bar.boundingBox())!.height;
  const live = await height();
  expect(live).toBeLessThan(50);
  // The other views show the session status in the top bar.
  await page.getByRole('tab', { name: 'History' }).click();
  await expect(bar.locator('.topbar-session')).toBeVisible();
  for (const width of [1366, 1440, 1536, 1600, 1920]) {
    await page.setViewportSize({ width, height: 768 });
    expect(await height(), `${width} px`).toBe(live);
    expect(await noHorizontalScroll(page, width)).toBe(true);
  }
  // A long lane name and the longer input text do not make a second row.
  await page.setViewportSize({ width: 1366, height: 768 });
  await bar.locator('.lane-badge').evaluate((badge) => (badge.textContent = 'A long name of a lane · 12'));
  await bar
    .locator('[data-readiness-indicator="source"]')
    .evaluate((badge) => (badge.lastChild!.textContent = 'CAMERA INPUT'));
  expect(await height()).toBe(live);
  expect(await noHorizontalScroll(page, 1366)).toBe(true);
  // A tablet needs two rows at most.
  for (const width of [768, 1024, 1180]) {
    await page.setViewportSize({ width, height: 768 });
    expect(await height(), `${width} px`).toBeLessThan(90);
    expect(await noHorizontalScroll(page, width)).toBe(true);
  }
});

test('FR-UI-007 the owner Live view fits a tablet and a phone', async ({ page }) => {
  await mockStation(page, 'owner', OWNER);
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Responsive fixture', exact: true })).toBeVisible();
  for (const [width, height] of [
    [1366, 768],
    [1180, 820],
    [1024, 768],
    [768, 1024],
    [390, 844],
  ]) {
    await page.setViewportSize({ width, height });
    const size = `${width} px`;
    await expect.poll(() => noHorizontalScroll(page, width), { message: size }).toBe(true);
    // Each metric tile, the series totals and the view tabs show their full text.
    const cut = await page
      .locator('.live-tile dt, .live-tile dd, .series-totals, .view-tab')
      .evaluateAll((items) =>
        items.filter((item) => item.scrollWidth > item.clientWidth + 1).map((item) => item.textContent),
      );
    expect(cut, size).toEqual([]);
    const strip = (await page.locator('.series-totals').boundingBox())!;
    expect(strip.x + strip.width, size).toBeLessThanOrEqual(width);
    // The shot log is on the page or in its scroll area.
    const log = page.locator('.shots-section tbody tr').first();
    await log.scrollIntoViewIfNeeded();
    await expect(log, size).toBeInViewport();
    // The loop panel stays on the screen.
    const loop = page.locator('.transport-loop');
    await loop.locator('summary').click();
    const panel = (await loop.locator('.transport-loop-panel').boundingBox())!;
    expect(panel.x, size).toBeGreaterThanOrEqual(0);
    expect(panel.x + panel.width, size).toBeLessThanOrEqual(width);
    await loop.locator('summary').click();
  }
});

for (const [width, height, touch] of [
  [1366, 768, false],
  // The touch controls are 44 px high, so the action row is higher too.
  [390, 844, true],
] as const) {
  test(`FR-UI-007 the actions of the New session dialog stay in view at ${width} px`, async ({ browser }) => {
    const context = await browser.newContext({
      viewport: { width, height },
      hasTouch: touch,
      isMobile: touch,
    });
    const page = await context.newPage();
    try {
      // The shared station can have a running session of another test.
      const idle = { ...snapshot, session_id: null, status: 'idle', shots: [] };
      await mockStation(page, 'owner', [...OWNER, 'session.new'], idle);
      await page.route('**/api/v1/session', (route) =>
        route.request().method() === 'POST'
          ? route.fulfill({ status: 500, json: { error: 'Fixture error' } })
          : route.fallback(),
      );
      await page.goto('/');
      await page.getByRole('button', { name: 'New session' }).first().click();
      const dialog = page.getByRole('form', { name: 'New session' });
      const create = dialog.getByRole('button', { name: 'Create session' });
      // No scroll is necessary to create a session.
      await expect(create).toBeInViewport({ ratio: 1 });
      const actionsTop = async () => (await dialog.locator('.dialog-actions').boundingBox())!.y;
      // The input source and the target show without a scroll.
      await expect(dialog.getByRole('group', { name: 'Session input source' })).toBeInViewport({ ratio: 1 });
      await expect(dialog.getByLabel('Target')).toBeInViewport({ ratio: 1 });
      // The actions do not cover a field that gets the focus.
      await dialog.getByText('More details').click();
      const last = dialog.locator('input, select, textarea').last();
      await last.focus();
      const field = (await last.boundingBox())!;
      expect(field.y + field.height).toBeLessThanOrEqual(await actionsTop());
      // A failed request shows its error above the actions.
      await dialog.getByLabel('Session name').focus();
      await create.click();
      const error = dialog.getByRole('alert');
      await expect(error).toBeInViewport({ ratio: 1 });
      const box = (await error.boundingBox())!;
      expect(box.y + box.height).toBeLessThanOrEqual((await actionsTop()) + 1);
      // The same error again: the user sees it after each attempt.
      await dialog.getByLabel('Session name').focus();
      await dialog.evaluate((form) => form.scrollTo(0, 0));
      await expect(error).not.toBeInViewport({ ratio: 1 });
      await create.click();
      await expect(error).toBeInViewport({ ratio: 1 });
    } finally {
      await close(context, page);
    }
  });
}

test('FR-UI-007 phone viewer layout', async ({ browser }, testInfo) => {
  const { context, page } = await touchPage(browser, { width: 390, height: 844 });
  try {
    await mockStation(page, 'viewer', []);
    await page.goto('/');
    await page.evaluate(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
    await page.reload();
    await expect(page.getByRole('heading', { name: 'Responsive fixture', exact: true })).toBeVisible();
    expect(await page.evaluate(() => matchMedia('(pointer: coarse)').matches)).toBe(true);
    expect(await noHorizontalScroll(page, 390)).toBe(true);
    expect(await wideElements(page, 390)).toEqual([]);
    // The top bar items stay in the viewport, and the view tabs do not overlap.
    for (const item of await page.locator('.topbar :is(a, button, span):visible').all()) {
      const box = (await item.boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(390);
    }
    const tabs = await page
      .getByRole('tablist', { name: 'Station views' })
      .getByRole('tab')
      .evaluateAll((items) =>
        items.map((item) => ({
          box: item.getBoundingClientRect(),
          text: item.scrollWidth <= item.clientWidth,
        })),
      );
    for (const [index, tab] of tabs.entries()) {
      expect(tab.text, `tab ${index} shows its full name`).toBe(true);
      if (index > 0) expect(tab.box.left).toBeGreaterThanOrEqual(tabs[index - 1].box.right);
    }
    // One column: the live target, the last shot and the shot list, in this order.
    const parts = [
      page.locator('.live-grid .target-stage'),
      page.getByRole('region', { name: 'Last shot and series' }),
      page.locator('.shots-section .table-scroll'),
    ];
    let bottom = 0;
    for (const part of parts) {
      await expect(part).toBeVisible();
      const box = (await part.boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(390);
      expect(box.width).toBeGreaterThanOrEqual(390 * 0.8);
      expect(box.y).toBeGreaterThanOrEqual(bottom - 1);
      bottom = box.y + box.height;
    }
    // The display controls of the target do not push the target down.
    const tools = (await page.locator('.live-grid .target-tools-top').boundingBox())!;
    const targetBox = (await parts[0].boundingBox())!;
    expect(tools.y).toBeGreaterThanOrEqual(targetBox.y + targetBox.height - 1);
    // The target uses the width of the phone, and the full target is on the screen.
    const stage = (await parts[0].boundingBox())!;
    const canvas = (await page.locator('.live-grid canvas.target-canvas').boundingBox())!;
    expect(canvas.width).toBeGreaterThanOrEqual(390 - 40);
    expect(stage.height).toBeLessThanOrEqual(844);
    await expect(page.locator('.shots-section tbody tr')).toHaveCount(3);
    // A viewer has no session commands.
    await expect(page.getByRole('button', { name: 'Simulate shot', exact: true })).toHaveCount(0);
    // A full-page screenshot turns off the touch emulation, so it comes last.
    await page.screenshot({ path: testInfo.outputPath('phone-viewer.png'), fullPage: true });
  } finally {
    await close(context, page);
  }
});

test('FR-UI-007 laptop live view fits 1366×768', async ({ page }, testInfo) => {
  await mockStation(page, 'owner', OWNER);
  await page.setViewportSize({ width: 1366, height: 768 });
  await page.goto('/');
  await page.evaluate(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Responsive fixture', exact: true })).toBeVisible();
  await page.screenshot({ path: testInfo.outputPath('laptop-live.png') });
  expect(
    await page.evaluate(
      () =>
        document.documentElement.scrollHeight <= window.innerHeight &&
        document.documentElement.scrollWidth <= window.innerWidth,
    ),
  ).toBe(true);
  // Each part is fully in the viewport, and no scroll container hides a part of it.
  const parts = {
    target: page.locator('.live-grid canvas.target-canvas'),
    metrics: page.getByRole('region', { name: 'Live control time metrics' }),
    graphs: page.getByRole('region', { name: 'Live distance and speed graphs' }),
    'shot log': page.locator('.shots-section'),
    'session controls': page.getByRole('button', { name: 'Simulate shot', exact: true }),
  };
  for (const [name, part] of Object.entries(parts)) {
    await expect(part, name).toBeInViewport({ ratio: 1 });
    const hidden = await part.evaluate((element) => {
      const box = element.getBoundingClientRect();
      for (let parent = element.parentElement; parent; parent = parent.parentElement) {
        const style = getComputedStyle(parent);
        if (!/(auto|scroll|hidden)/.test(style.overflowY + style.overflowX)) continue;
        const frame = parent.getBoundingClientRect();
        if (box.top < frame.top - 1 || box.bottom > frame.bottom + 1) return true;
        if (box.left < frame.left - 1 || box.right > frame.right + 1) return true;
      }
      return false;
    });
    expect(hidden, `${name} is cut by a scroll container`).toBe(false);
  }
  // The shot log shows its rows.
  await expect(page.locator('.shots-section tbody tr').first()).toBeInViewport({ ratio: 1 });
});

/** A headless browser has no pull gesture, so the test checks the style that turns it off. */
test('FR-UI-007 a pull-down or a swipe at the edge of the page does not reload or leave it', async ({
  page,
}) => {
  await page.goto('/');
  const style = await page.evaluate(() => getComputedStyle(document.documentElement).overscrollBehavior);
  expect(style).toBe('none');
});

/**
 * The page size of a 1366×768 laptop, and of a 1920×1080 laptop with 150 %
 * scaling, without the bars of the browser and of the desktop.
 */
for (const [width, height] of [
  [1366, 640],
  [1280, 600],
  [1280, 560],
])
  test(`FR-UI-007 the Live view of a low laptop screen shows the complete target (${width}×${height})`, async ({
    page,
  }) => {
    await mockStation(page, 'owner', OWNER);
    await page.setViewportSize({ width, height });
    await page.goto('/');
    await expect(page.getByRole('heading', { name: 'Responsive fixture' })).toBeVisible();
    const footer = (await page.locator('.status-footer').boundingBox())!;
    const target = page.locator('.live-grid canvas.target-canvas');
    const replay = page.locator('.live-grid .target-tools-bottom');
    for (const part of [target, replay]) {
      const box = (await part.boundingBox())!;
      expect(box.y).toBeGreaterThan(0);
      expect(box.y + box.height).toBeLessThanOrEqual(footer.y + 1);
    }
    expect((await target.boundingBox())!.height).toBeGreaterThanOrEqual(200);
    expect(await noHorizontalScroll(page, width)).toBe(true);
    // The display options open above the other parts, not cut by the panel.
    await page.locator('.display-options summary').click();
    await expect(page.locator('.display-options-grid')).toBeInViewport({ ratio: 1 });
  });

test('FR-UI-007 a phone shows the main controls and the complete target without a scroll', async ({
  browser,
}) => {
  const { context, page } = await touchPage(browser, { width: 390, height: 844 });
  try {
    await mockStation(page, 'owner', [...OWNER, 'calib.last_shot', 'session.sighter', 'session.phase.next'], {
      ...snapshot,
      preset_name: 'Free training',
      shot_kind: 'sighter',
      sighter: true,
      actions: { undo: true, sighter: true, next_phase: true, preview: true },
    });
    await page.goto('/');
    const button = (name: string) => page.getByRole('button', { name, exact: true });
    const main = ['Sighters on', 'Next phase', 'Pause session', 'End session'];
    for (const name of main) await expect(button(name)).toBeInViewport({ ratio: 1 });
    await expect(page.locator('.live-grid canvas.target-canvas')).toBeInViewport({ ratio: 1 });

    const others = ['Adjust last shot', 'Undo shot', 'Simulate shot', 'Distance mode', 'Integer scores'];
    for (const name of others) await expect(button(name)).toBeHidden();
    await button('More controls').click();
    for (const name of [...main, ...others]) await expect(button(name)).toBeVisible();
    await expect(button('More controls')).toHaveAttribute('aria-expanded', 'true');
    expect(await noHorizontalScroll(page, 390)).toBe(true);
    await button('More controls').click();
    await expect(button('Undo shot')).toBeHidden();

    // A larger screen shows all controls at once.
    await page.setViewportSize({ width: 820, height: 1180 });
    await expect(button('Undo shot')).toBeVisible();
    await expect(button('More controls')).toBeHidden();
  } finally {
    await close(context, page);
  }
});

test('FR-UI-007 a phone in landscape shows the complete target after a scroll', async ({ page }) => {
  await mockStation(page, 'owner', OWNER);
  for (const [width, height] of [
    [844, 390],
    [667, 375],
  ]) {
    await page.setViewportSize({ width, height });
    await page.goto('/');
    const target = page.locator('.live-grid canvas.target-canvas');
    await expect(async () => {
      await target.scrollIntoViewIfNeeded();
      await expect(target).toBeInViewport({ ratio: 0.99 });
    }).toPass();
  }
});

test('FR-UI-007 a tap on a field does not zoom the page of a phone', async ({ browser }) => {
  const { context, page } = await touchPage(browser, { width: 390, height: 844 });
  try {
    await page.addInitScript(() => {
      if (location.protocol !== 'about:') localStorage.setItem('oosst.v1.view.ui_mode', 'advanced');
    });
    const check = async (view: string) => {
      expect.soft(await zoomingFields(page), view).toEqual([]);
      expect.soft(await noHorizontalScroll(page, 390), view).toBe(true);
    };
    const idle = { ...snapshot, session_id: null, status: 'idle', shots: [] };
    await mockStation(page, 'owner', [...OWNER, 'session.new'], idle);
    await page.goto('/');
    await page.getByRole('button', { name: 'New session' }).first().click();
    const dialog = page.getByRole('form', { name: 'New session' });
    await dialog.getByText('More details').click();
    await expect(dialog.getByRole('textbox', { name: 'Notes' })).toBeVisible();
    await check('New session');
    for (const group of ['camera', 'detection', 'calibration', 'sound', 'display', 'library', 'station']) {
      await page.goto('about:blank');
      await page.goto(`/#settings/${group}`);
      await expect(page.locator('.settings-nav-tab.active')).toBeVisible();
      await check(`Settings, ${group}`);
    }
    await page.goto('/#tools');
    await expect(page.getByLabel('Practice distance (m)')).toBeVisible();
    await check('Tools');
    await openFixtureSession(page);
    await check('History');
  } finally {
    await close(context, page);
  }
});
