import { expect, test, type Page } from '@playwright/test';
import { openFixtureSession } from './historyFixture';

/**
 * One control style (FR-UI-009, docs/13 §12). The History view uses a
 * mocked saved session, so the test never changes the shared station
 * library.
 */

const SETTINGS_GROUPS = ['camera', 'detection', 'calibration', 'sound', 'display', 'library', 'station'];

/**
 * The controls that FR-UI-009 does not cover, with the reason. The style
 * check of the web tests (`controlStyle.test.ts`) has the same list.
 */
const EXEMPT = [
  // A tab is navigation (docs/13 §2 and §7), not a control of a row.
  '[role="tab"]',
  // A session of the History list is a list row with several lines of text.
  '.history-session',
  // These buttons show as a link inside a line of text.
  '.link-button',
  '.text-action',
  '.stats-link',
  '.advanced-changed-show',
].join(', ');

interface Finding {
  control: string;
  height: number;
  fontFamily: string;
  fontSize: string;
}

/** The visible buttons, text and number inputs and selects that do not have the control tokens. */
async function controlFindings(page: Page): Promise<Finding[]> {
  return page.evaluate((exempt) => {
    const root = getComputedStyle(document.documentElement);
    const height = parseFloat(root.getPropertyValue('--control-height'));
    const probe = document.createElement('span');
    probe.style.fontFamily = 'var(--control-font-family)';
    probe.style.fontSize = 'var(--control-font-size)';
    document.body.append(probe);
    const font = getComputedStyle(probe);
    const [family, size] = [font.fontFamily, font.fontSize];
    probe.remove();
    const findings: Finding[] = [];
    const controls = document.querySelectorAll<HTMLElement>(
      'button, select, input:not([type="checkbox"], [type="radio"], [type="range"], [type="color"], [type="file"], [type="hidden"])',
    );
    for (const control of controls) {
      if (control.closest(exempt)) continue;
      const box = control.getBoundingClientRect();
      const style = getComputedStyle(control);
      if (box.width === 0 || box.height === 0 || style.visibility === 'hidden') continue;
      if (Math.abs(box.height - height) <= 1 && style.fontFamily === family && style.fontSize === size)
        continue;
      const name =
        control.getAttribute('aria-label') ?? control.textContent?.trim().slice(0, 30) ?? control.className;
      findings.push({
        control: `${control.tagName.toLowerCase()}.${[...control.classList].join('.')} "${name}"`,
        height: Math.round(box.height * 10) / 10,
        fontFamily: style.fontFamily,
        fontSize: style.fontSize,
      });
    }
    return findings;
  }, EXEMPT);
}

test.describe('FR-UI-009 one control style', () => {
  test.use({ viewport: { width: 1280, height: 800 } });

  test.afterEach(async ({ page }) => {
    await page.unrouteAll({ behavior: 'ignoreErrors' });
  });

  test('FR-UI-009 same height and font in Live, Coach, Settings, History and Tools', async ({ page }) => {
    const findings: Record<string, Finding[]> = {};
    const check = async (view: string) => {
      const found = await controlFindings(page);
      if (found.length) findings[view] = found;
    };
    await page.goto('/');
    await expect(page.getByRole('tab', { name: 'Live' })).toHaveAttribute('aria-selected', 'true');
    await check('live');
    await page.getByRole('tab', { name: 'Coach' }).click();
    await expect(page.getByRole('tab', { name: 'Coach' })).toHaveAttribute('aria-selected', 'true');
    await check('coach');
    for (const group of SETTINGS_GROUPS) {
      await page.goto(`/#settings/${group}`);
      await expect(page.locator('.settings-nav-tab.active')).toBeVisible();
      await check(`settings/${group}`);
    }
    await openFixtureSession(page);
    await check('history');
    await page.getByRole('tab', { name: 'Tools' }).click();
    await expect(page.getByRole('tab', { name: 'Tools' })).toHaveAttribute('aria-selected', 'true');
    await check('tools');
    expect(findings).toEqual({});
  });
});
