import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type Locator, type Page } from '@playwright/test';
import { openSettings, selectSettingsGroup, SETTINGS_GROUP_NAMES } from './settingsNav';
import { practiceAppSettings } from './appSettings';

/**
 * Keyboard pass (docs/20 M9, NFR-USA-003, docs/13 §1 principle 7 and §12).
 * The tests use the keyboard only, after the first click that selects the
 * view. The file starts its own station: a session of a parallel test adds
 * controls to the Live and Coach views, and its end-of-session summary
 * takes the focus. The tests of the file run one after the other, and the
 * last test creates and ends a session.
 */
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 1100;
const base = `http://127.0.0.1:${port}`;
test.use({ baseURL: base });

let station: ChildProcess | null = null;

test.beforeAll(async ({ request }) => {
  const id = randomUUID();
  station = spawn(
    join(process.cwd(), '..', 'target', 'debug', 'oosst-station'),
    ['--no-open', '--port', String(port)],
    {
      env: {
        ...process.env,
        OOSST_PORT: String(port),
        OOSST_HISTORY_PATH: join(tmpdir(), `oosst-e2e-keyboard-${id}`, 'oosst.db'),
        OOSST_SETTINGS_PATH: join(tmpdir(), `oosst-e2e-keyboard-${id}.json`),
        OOSST_APP_SETTINGS_PATH: practiceAppSettings(join(tmpdir(), `oosst-e2e-keyboard-${id}-app.json`)),
      },
      stdio: 'ignore',
    },
  );
  await expect
    .poll(async () => (await request.get(`${base}/api/v1/info`).catch(() => null))?.ok() ?? false, {
      timeout: 30_000,
    })
    .toBe(true);
});

test.afterAll(() => {
  station?.kill();
  station = null;
});

const VIEWS = ['Live', 'Coach', 'Settings', 'History', 'Tools', 'Diagnostics'] as const;

/** One stop of the Tab sequence. */
interface Stop {
  label: string;
  ring: boolean;
  inTopbar: boolean;
  /** The element had the focus before, with other elements between: the focus goes round in a part of the page. */
  again: boolean;
}

/** Describes the focused element and checks its focus ring. */
async function focused(page: Page): Promise<Stop | null> {
  return page.evaluate(() => {
    const element = document.activeElement;
    if (!element || element === document.body || element === document.documentElement) return null;
    // A date field keeps the focus for its parts, so only a return after other elements counts.
    const track = window as unknown as { kbSeen?: WeakSet<Element>; kbLast?: Element };
    track.kbSeen ??= new WeakSet();
    const again = track.kbSeen.has(element) && track.kbLast !== element;
    track.kbSeen.add(element);
    track.kbLast = element;
    // The ring colour is the `--c-amber-50` token of the active theme.
    const probe = document.createElement('span');
    probe.style.color = 'var(--c-amber-50)';
    document.body.append(probe);
    const token = getComputedStyle(probe).color;
    probe.remove();
    // The picker button of a date field has the focus in the field (Chromium):
    // the field shows the ring.
    const style = getComputedStyle(element);
    const ring =
      style.outlineStyle === 'solid' && parseFloat(style.outlineWidth) >= 2 && style.outlineColor === token;
    const name = (
      element.getAttribute('aria-label') ??
      element.getAttribute('title') ??
      element.textContent ??
      ''
    )
      .trim()
      .slice(0, 40);
    const role = element.getAttribute('role');
    return {
      label: `${element.tagName.toLowerCase()}${role ? `[${role}]` : ''}.${(element.getAttribute('class') ?? '').split(' ')[0]} "${name}"`,
      ring,
      inTopbar: Boolean(element.closest('header.topbar')),
      again,
    };
  });
}

/**
 * Presses Tab from the start of the page until the focus leaves the page.
 * `wrapped` is false when the focus goes back to an element that had it
 * before (a keyboard trap), or when `limit` stops are not enough. A session
 * of a parallel test adds 4 stops per shot to the Live and Coach views.
 */
async function tabCycle(page: Page, limit = 2000): Promise<{ stops: Stop[]; wrapped: boolean }> {
  await page.evaluate(() => {
    const track = window as unknown as { kbSeen?: WeakSet<Element>; kbLast?: Element };
    track.kbSeen = new WeakSet();
    track.kbLast = undefined;
  });
  await page.locator('body').click({ position: { x: 2, y: 2 } });
  const stops: Stop[] = [];
  for (let step = 0; step < limit; step += 1) {
    await page.keyboard.press('Tab');
    const stop = await focused(page);
    if (!stop) return { stops, wrapped: true };
    stops.push(stop);
    if (stop.again) return { stops, wrapped: false };
  }
  return { stops, wrapped: false };
}

const inside = (dialog: Locator) => dialog.evaluate((element) => element.contains(document.activeElement));

async function openView(page: Page, view: (typeof VIEWS)[number]) {
  await page.goto('/');
  await page.getByRole('tab', { name: view, exact: true }).click();
  await page.waitForTimeout(500);
}

for (const view of VIEWS) {
  test(`NFR-USA-003 keyboard: the skip link moves the focus to the main content of the ${view} view`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1440, height: 1000 });
    await openView(page, view);
    await page.locator('body').click({ position: { x: 2, y: 2 } });
    await page.keyboard.press('Tab');
    const skip = page.getByRole('link', { name: 'Skip to main content' });
    await expect(skip).toBeFocused();
    // The link shows when it has the focus.
    const box = await skip.boundingBox();
    expect(box?.width ?? 0).toBeGreaterThan(20);
    expect(box?.y ?? -1).toBeGreaterThanOrEqual(0);
    expect((await focused(page))?.ring).toBe(true);
    await page.keyboard.press('Enter');
    await expect(page.locator('#main-content')).toBeFocused();
    // The next Tab goes to a control of the view, not to the top bar.
    await page.keyboard.press('Tab');
    const next = await focused(page);
    expect(next).not.toBeNull();
    expect(next?.inTopbar).toBe(false);
    // The link does not change the URL (the Settings and Tools views keep their hash).
    expect(new URL(page.url()).hash).not.toBe('#main-content');
  });
}

for (const theme of ['dark', 'light'] as const) {
  for (const view of VIEWS) {
    test(`NFR-USA-003 keyboard: Tab reaches each control of the ${view} view with a focus ring and no trap (${theme} theme)`, async ({
      page,
    }) => {
      test.setTimeout(120_000);
      await page.setViewportSize({ width: 1440, height: 1000 });
      await page.goto('/');
      await page.getByLabel('Theme').selectOption(theme);
      await page.getByRole('tab', { name: view, exact: true }).click();
      await page.waitForTimeout(500);
      const groups: readonly string[] = view === 'Settings' ? SETTINGS_GROUP_NAMES : [''];
      for (const group of groups) {
        if (group) {
          await selectSettingsGroup(page, group as (typeof SETTINGS_GROUP_NAMES)[number]);
          await page.waitForTimeout(500);
        }
        const { stops, wrapped } = await tabCycle(page);
        expect(wrapped, `${view} ${group}: the focus left the page`).toBe(true);
        expect(stops.length, `${view} ${group}`).toBeGreaterThan(10);
        expect(
          stops.filter((stop) => !stop.ring).map((stop) => stop.label),
          `${view} ${group}: no focus ring`,
        ).toEqual([]);
      }
    });
  }
}

test('NFR-USA-003 keyboard: the check finds a keyboard trap', async ({ page }) => {
  await openView(page, 'Tools');
  await page.evaluate(() => {
    const trap = document.createElement('div');
    trap.className = 'probe-trap';
    const first = document.createElement('button');
    const second = document.createElement('button');
    first.textContent = 'In';
    second.textContent = 'Out';
    // Tab on the second button goes back to the first: a trap.
    second.addEventListener('keydown', (event) => {
      if (event.key !== 'Tab') return;
      event.preventDefault();
      first.focus();
    });
    trap.append(first, second);
    document.body.prepend(trap);
  });
  const { stops, wrapped } = await tabCycle(page);
  expect(wrapped).toBe(false);
  expect(stops.at(-1)?.again).toBe(true);
  expect(stops.at(-1)?.label).toMatch(/"(In|Out)"$/);
});

test('NFR-USA-003 keyboard: Shift+Tab goes back through the controls in the reverse order', async ({
  page,
}) => {
  // The Tools view: its controls do not change when a parallel test starts a session.
  await openView(page, 'Tools');
  // 15 stops: fewer than the view has, so the focus is still on the last stop.
  const cycle = await tabCycle(page, 15);
  expect(cycle.wrapped).toBe(false);
  const forward = cycle.stops.map((stop) => stop.label);
  const backward: string[] = [];
  for (let step = 0; step < forward.length - 1; step += 1) {
    await page.keyboard.press('Shift+Tab');
    backward.push((await focused(page))?.label ?? 'body');
  }
  expect(backward).toEqual(forward.slice(0, -1).reverse());
});

test('NFR-USA-003 keyboard: the arrow keys, Home and End move in the view tabs', async ({ page }) => {
  await openView(page, 'Live');
  const views = page.getByRole('tablist', { name: 'Station views' });
  const tab = (name: string) => views.getByRole('tab', { name, exact: true });
  await tab('Live').focus();
  await page.keyboard.press('ArrowRight');
  await expect(tab('Coach')).toBeFocused();
  await expect(tab('Coach')).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('End');
  await expect(tab('Diagnostics')).toBeFocused();
  await expect(tab('Diagnostics')).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('ArrowRight');
  await expect(tab('Live')).toBeFocused();
  await page.keyboard.press('ArrowLeft');
  await expect(tab('Diagnostics')).toBeFocused();
  await page.keyboard.press('Home');
  await expect(tab('Live')).toBeFocused();
  await expect(tab('Live')).toHaveAttribute('aria-selected', 'true');
});

test('NFR-USA-003 keyboard: the arrow keys move in the session panel tabs of the Live view', async ({
  page,
}) => {
  await openView(page, 'Live');
  const panels = page.getByRole('tablist', { name: 'Session panels' });
  const first = panels.getByRole('tab').first();
  await first.click();
  await expect(first).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('ArrowRight');
  const second = panels.getByRole('tab').nth(1);
  await expect(second).toBeFocused();
  await expect(second).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('ArrowLeft');
  await expect(first).toBeFocused();
  await expect(first).toHaveAttribute('aria-selected', 'true');
});

test('NFR-USA-003 keyboard: the shortcut dialog takes the focus, keeps it, closes with Escape and gives it back', async ({
  page,
}) => {
  await openView(page, 'Live');
  const opener = page.getByRole('button', { name: 'Keyboard shortcuts' });
  await opener.focus();
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Keyboard shortcuts' });
  await expect(dialog).toBeVisible();
  await expect.poll(() => inside(dialog)).toBe(true);
  // More Tab presses than the dialog has controls: the focus stays in it.
  const controls = await dialog.locator('button').count();
  for (let step = 0; step < controls + 3; step += 1) {
    await page.keyboard.press('Tab');
    expect(await inside(dialog)).toBe(true);
  }
  for (let step = 0; step < 3; step += 1) {
    await page.keyboard.press('Shift+Tab');
    expect(await inside(dialog)).toBe(true);
  }
  await page.keyboard.press('Escape');
  await expect(dialog).toHaveCount(0);
  await expect(opener).toBeFocused();
});

test('NFR-USA-003 keyboard: a confirmation in the page takes the focus and Escape gives it back', async ({
  page,
}) => {
  // No delete reaches the shared station.
  await page.route(/\/api\/v1\/data\/delete-sessions$/, (route) => route.abort());
  await page.goto('/');
  await openSettings(page, 'Station');
  const band = page.getByRole('region', { name: 'Data' });
  const opener = band.getByRole('button', { name: 'Delete all sessions' });
  await opener.focus();
  await page.keyboard.press('Enter');
  const confirm = band.getByRole('dialog', { name: 'Confirm the delete' });
  await expect(confirm.getByRole('textbox')).toBeFocused();
  // Escape cancels: nothing is deleted, and the button has the focus again.
  await page.keyboard.press('Escape');
  await expect(confirm).toHaveCount(0);
  await expect(opener).toBeFocused();
});

/** Tab and Shift+Tab more often than the dialog has controls: the focus stays in it. */
async function expectTrap(page: Page, dialog: Locator) {
  await expect.poll(() => inside(dialog)).toBe(true);
  const controls = await dialog.locator('button, input, select, textarea, a[href], summary').count();
  for (let step = 0; step < controls + 2; step += 1) {
    await page.keyboard.press('Tab');
    expect(await inside(dialog), `Tab ${step + 1}`).toBe(true);
  }
  for (let step = 0; step < controls + 2; step += 1) {
    await page.keyboard.press('Shift+Tab');
    expect(await inside(dialog), `Shift+Tab ${step + 1}`).toBe(true);
  }
}

test('NFR-USA-003 keyboard: the session dialogs take the focus, keep it, close with Escape and give it back', async ({
  page,
  request,
}) => {
  test.setTimeout(90_000);
  await request.post(`${base}/api/v1/session/action`, { data: { name: 'session.end' } });
  await page.goto(base);

  // New session: the focus goes to the session name.
  const opener = page.getByRole('button', { name: 'New session' });
  await opener.focus();
  await page.keyboard.press('Enter');
  const setup = page.getByRole('form', { name: 'New session' });
  await expect(setup.getByLabel('Session name')).toBeFocused();
  await expectTrap(page, setup);
  await page.keyboard.press('Escape');
  await expect(setup).toHaveCount(0);
  await expect(opener).toBeFocused();

  // The keyboard fills in the dialog and creates the session.
  await page.keyboard.press('Enter');
  await expect(setup.getByLabel('Session name')).toBeFocused();
  await setup.getByRole('button', { name: 'Simulator' }).focus();
  await page.keyboard.press('Space');
  await setup.getByLabel('Session name').focus();
  await page.keyboard.press('Control+A');
  await page.keyboard.type('Keyboard session');
  await page.keyboard.press('Enter');
  await expect(setup).toHaveCount(0);
  await expect(page.getByText('RUNNING')).toBeVisible();
  await expect
    .poll(
      async () => {
        await request.post(`${base}/api/v1/session/action`, { data: { name: 'sim.shot' } });
        return ((await (await request.get(`${base}/api/v1/session`)).json()) as { shots: unknown[] }).shots
          .length;
      },
      { timeout: 30_000 },
    )
    .toBeGreaterThan(0);

  // End of session: the summary opens without a click and takes the focus.
  const end = page.getByRole('button', { name: 'End session' });
  await end.focus();
  await page.keyboard.press('Enter');
  const summary = page.getByRole('dialog', { name: 'End of session summary' });
  await expect(summary).toBeVisible();
  await expectTrap(page, summary);
  await page.keyboard.press('Escape');
  await expect(summary).toHaveCount(0);
  // The End session button is gone: the focus goes to the main content.
  await expect(page.locator('#main-content')).toBeFocused();

  // The Summary button opens it again and gets the focus back.
  const again = page.getByRole('button', { name: 'Summary', exact: true });
  await again.focus();
  await page.keyboard.press('Enter');
  await expect(summary).toBeVisible();
  await expect.poll(() => inside(summary)).toBe(true);
  await page.keyboard.press('Escape');
  await expect(summary).toHaveCount(0);
  await expect(again).toBeFocused();

  // History delete: the confirmation takes the focus on Cancel.
  await page.getByRole('tab', { name: 'History', exact: true }).click();
  await page
    .getByRole('complementary', { name: 'Saved sessions' })
    .getByRole('button', { name: /Keyboard session/ })
    .first()
    .click();
  const remove = page.getByRole('button', { name: 'Delete session', exact: true });
  await remove.focus();
  await page.keyboard.press('Enter');
  const confirm = page.getByRole('form', { name: 'Delete session' });
  await expect(confirm.getByRole('button', { name: 'Cancel' })).toBeFocused();
  await expectTrap(page, confirm);
  await page.keyboard.press('Escape');
  await expect(confirm).toHaveCount(0);
  await expect(remove).toBeFocused();
});
