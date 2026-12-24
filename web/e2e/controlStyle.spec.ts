import { expect, test, type Page } from '@playwright/test';
import { openFixtureSession } from './historyFixture';
import { openSettings } from './settingsNav';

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
    // Each check box and radio button has the one accent colour.
    probe.style.color = 'var(--lime)';
    document.body.append(probe);
    const accent = getComputedStyle(probe).color;
    probe.remove();
    for (const box of document.querySelectorAll<HTMLElement>('input:is([type="checkbox"], [type="radio"])')) {
      const color = getComputedStyle(box).accentColor;
      if (color !== accent)
        findings.push({
          control: `check box "${box.closest('label')?.textContent?.trim().slice(0, 30)}" ${color}`,
          height: 0,
          fontFamily: '',
          fontSize: '',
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

  test('FR-UI-009 the parts of a numbers field keep the control height when a label wraps', async ({
    page,
  }) => {
    // At 1200 px some part labels of the release quality weights wrap to two
    // lines. Before the fix, the other inputs of that row stretched to 41 px,
    // so the style check failed only at some widths.
    await page.setViewportSize({ width: 1200, height: 800 });
    await page.goto('/#settings/display');
    const parts = page.locator('[data-setting-key="metrics.release_quality_weights"] input');
    await expect(parts.first()).toBeVisible();
    const boxes = await parts.evaluateAll((inputs) =>
      inputs.map((input) => {
        const box = input.getBoundingClientRect();
        return { id: input.id, height: Math.round(box.height), bottom: Math.round(box.bottom) };
      }),
    );
    const height = await page.evaluate(() =>
      parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--control-height')),
    );
    expect(boxes.length).toBeGreaterThan(1);
    expect(boxes.filter((box) => box.height !== height)).toEqual([]);
    // The inputs of one row align on one bottom edge.
    const rows = new Map<number, number[]>();
    for (const box of boxes) rows.set(box.bottom, [...(rows.get(box.bottom) ?? []), box.height]);
    expect(rows.size).toBeLessThan(boxes.length);
  });

  test('FR-UI-009 the History action row has one height and one top edge', async ({ page }) => {
    await openFixtureSession(page);
    const row = page.locator('.history-session-actions');
    const controls = [
      row.getByRole('button', { name: 'Shot group', exact: true }),
      row.getByLabel('Shot delay of live shots (µs)', { exact: true }),
      row.getByRole('button', { name: 'Apply delay', exact: true }),
      row.getByLabel('Export'),
      row.getByRole('button', { name: 'Delete session', exact: true }),
    ];
    const boxes = [];
    for (const control of controls) {
      await expect(control).toBeVisible();
      const box = await control.boundingBox();
      if (!box) throw new Error('control not laid out');
      boxes.push(box);
    }
    // Each label is beside its control, one line high, in the font of the buttons.
    // The unit of the delay is in its label.
    const buttonFont = await controls[0].evaluate((element) => getComputedStyle(element).fontSize);
    for (const label of await row.locator('label').all()) {
      const box = await label.boundingBox();
      if (!box) throw new Error('label not laid out');
      expect(box.height).toBeLessThanOrEqual(boxes[1].height + 1);
      expect(await label.evaluate((element) => getComputedStyle(element).fontSize)).toBe(buttonFont);
    }
    const tops = boxes.map((box) => box.y);
    const heights = boxes.map((box) => box.height);
    expect(Math.max(...tops) - Math.min(...tops)).toBeLessThanOrEqual(1);
    expect(Math.max(...heights) - Math.min(...heights)).toBeLessThanOrEqual(1);
    // One row: each control is to the right of the control before it.
    for (let index = 1; index < boxes.length; index += 1) {
      expect(boxes[index].x).toBeGreaterThan(boxes[index - 1].x + boxes[index - 1].width - 1);
    }
  });

  /**
   * The tables of the History session page that clip text: a cell whose
   * text is wider than the cell, or a table that is wider than the area
   * that holds it when that area does not scroll.
   */
  async function clippedTables(page: Page): Promise<string[]> {
    return page.evaluate(() => {
      const findings: string[] = [];
      for (const table of document.querySelectorAll<HTMLTableElement>('.history-analysis table')) {
        const box = table.getBoundingClientRect();
        if (box.width === 0 || box.height === 0) continue;
        const name = table.getAttribute('aria-label') ?? table.className;
        for (const cell of table.querySelectorAll<HTMLElement>('th, td')) {
          if (cell.scrollWidth > cell.clientWidth + 1)
            findings.push(`${name}: cell "${cell.textContent?.trim()}" is clipped`);
        }
        let area = table.parentElement;
        while (area && getComputedStyle(area).overflowX === 'visible') area = area.parentElement;
        if (!area || area === document.documentElement || area === document.body) continue;
        const scrolls = /auto|scroll/.test(getComputedStyle(area).overflowX);
        if (box.width > area.clientWidth + 1 && !scrolls)
          findings.push(`${name}: the table is clipped by its panel`);
      }
      if (document.documentElement.scrollWidth > window.innerWidth)
        findings.push('the page scrolls horizontally');
      return findings;
    });
  }

  /**
   * The filters of the History sidebar that clip their text: a select or
   * an input that is narrower than its own content (the widest option of a
   * select, the date pattern of a date input).
   */
  async function clippedFilters(page: Page): Promise<string[]> {
    return page.evaluate(() => {
      const findings: string[] = [];
      const controls = document.querySelectorAll<HTMLElement>(
        '.history-library .history-scope select, .history-library .history-scope input, .history-library .history-filter input',
      );
      if (controls.length === 0) findings.push('no filters');
      for (const control of controls) {
        const box = control.getBoundingClientRect();
        if (box.width === 0) continue;
        const probe = control.cloneNode(true) as HTMLElement;
        probe.style.cssText = 'position:absolute;visibility:hidden;width:auto;min-width:0;max-width:none';
        control.parentElement?.append(probe);
        const natural = probe.getBoundingClientRect().width;
        probe.remove();
        if (natural > box.width + 1)
          findings.push(
            `${control.getAttribute('aria-label') ?? control.parentElement?.textContent?.trim()}: ${Math.round(box.width)} px < ${Math.round(natural)} px`,
          );
      }
      return findings;
    });
  }

  for (const [width, height] of [
    [1280, 800],
    [820, 1180],
  ]) {
    test(`FR-HIST-001 FR-UI-009 History sidebar filters fit at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      await openFixtureSession(page);
      const scope = page.locator('.history-library .history-scope');
      await expect(scope.getByLabel('Discipline', { exact: true })).toBeVisible();
      expect(await clippedFilters(page)).toEqual([]);
      // One filter per row: each label is below the label before it.
      const tops = await scope
        .locator(':scope > label')
        .evaluateAll((labels) => labels.map((label) => label.getBoundingClientRect().top));
      expect(tops.length).toBeGreaterThanOrEqual(5);
      for (let index = 1; index < tops.length; index += 1)
        expect(tops[index]).toBeGreaterThan(tops[index - 1]);
    });

    test(`FR-UI-009 no clipped tables in History at ${width}x${height}`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      await openFixtureSession(page);
      const series = page.getByRole('table', { name: 'Series statistics' });
      await expect(series.locator('tbody tr')).toHaveCount(13);
      await expect(series.getByRole('columnheader', { name: 'MPI X/Y mm' })).toBeVisible();
      await series.scrollIntoViewIfNeeded();
      expect(await clippedTables(page)).toEqual([]);
      if (width >= 1280) {
        // At the desktop width, the series table fits its panel: each column shows.
        const area = series.locator('xpath=..');
        expect(await area.evaluate((element) => element.scrollWidth <= element.clientWidth + 1)).toBe(true);
      }
    });
  }
});

test('FR-UI-009 a disabled control looks different from a control in use', async ({ page }) => {
  await page.goto('/');
  await openSettings(page, 'Library');
  const row = page
    .locator('section.equipment-profiles')
    .getByRole('listitem')
    .filter({ has: page.getByText('CURRENT', { exact: true }) });
  const edit = row.getByRole('button', { name: 'Edit' });
  await expect(edit).toBeEnabled();
  await expect(edit).toHaveCSS('opacity', '1');
  for (const name of [/^Delete /, /^(Make|Use) /]) {
    const button = row.getByRole('button', { name });
    await expect(button).toBeDisabled();
    await expect(button).toHaveCSS('opacity', '0.5');
    await expect(button).toHaveCSS('cursor', 'not-allowed');
  }
});
