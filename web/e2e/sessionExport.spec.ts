/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';

/**
 * History exports (FR-DATA-004, FR-REP-007). The history API is mocked, so
 * the test never changes the shared station session.
 */

const sessionsById = {
  'compare-a': { title: 'Compare fixture A', offset: 100 },
  'compare-b': { title: 'Compare fixture B', offset: 90 },
} as const;
type Id = keyof typeof sessionsById;

const shotsFor = (id: Id) =>
  [1, 2, 3, 4, 5].map((number) => ({
    id: number - 1,
    number,
    t_us: number * 5_000_000,
    x_mm: number - 3,
    y_mm: 0,
    score_int: Math.floor((sessionsById[id].offset + number) / 10),
    score_tenths: sessionsById[id].offset + number,
    inner_ten: false,
    kind: 'match',
    status: 'valid',
    display_number: number,
    series_index: 1,
    run: 1,
  }));
const analysis = {
  shots: 5,
  total_int: 50,
  total_tenths: 515,
  average_tenths: 103,
  inner_tens: 0,
  series_tenths: [],
};

function trace(id: Id, number: number, beforeMs: number, afterMs: number) {
  const shot = shotsFor(id).find((item) => item.number === number)!;
  const points = [];
  for (let t = -beforeMs; t <= afterMs; t += 10) {
    const angle = (t / 1000) * 2 * Math.PI;
    points.push({
      t_us: shot.t_us + t * 1000,
      x_mm: shot.x_mm + Math.cos(angle) * 3,
      y_mm: shot.y_mm + Math.sin(angle) * 3,
      break_before: t === -beforeMs,
      seq: t + beforeMs + 1,
    });
  }
  return { number, t_us: shot.t_us, x_mm: shot.x_mm, y_mm: shot.y_mm, points };
}

async function mockHistory(page: Page) {
  const target = (await (await page.request.get('/api/v1/targets/issf_10m_air_pistol')).json()) as unknown;
  await page.route(/\/api\/v1\/history\/sessions/, (route) => {
    const url = new URL(route.request().url());
    const path = url.pathname;
    if (path.endsWith('/history/sessions'))
      return route.fulfill({
        json: (Object.keys(sessionsById) as Id[]).map((id, index) => ({
          id,
          title: sessionsById[id].title,
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
          status: 'ended',
          elapsed_us: 30_000_000,
          started_utc: `2026-11-2${index}T10:00:00Z`,
          updated_utc: `2026-11-2${index}T10:00:30Z`,
          analysis,
        })),
      });
    const id = (/\/sessions\/(compare-[ab])/.exec(path)?.[1] ?? 'compare-a') as Id;
    const shots = shotsFor(id);
    if (path.endsWith('/metrics'))
      return route.fulfill({
        json: {
          control_ms: 1000,
          definitions: [],
          rows: shots.map((shot) => ({ number: shot.number, metrics: { aiming_time_s: shot.number } })),
        },
      });
    if (path.endsWith('/traces')) {
      const numbers = (url.searchParams.get('shots') ?? '').split(',').map(Number);
      const before = Number(url.searchParams.get('before_ms'));
      const after = Number(url.searchParams.get('after_ms'));
      return route.fulfill({ json: { traces: numbers.map((number) => trace(id, number, before, after)) } });
    }
    const shotPath = /\/shots\/(\d+)$/.exec(path);
    if (shotPath) {
      const shot = shots.find((item) => item.number === Number(shotPath[1]))!;
      return route.fulfill({
        json: {
          shot,
          points: trace(id, shot.number, 1500, 500).points.map((point, index) => ({
            ...point,
            seq: index + 1,
          })),
          complete: true,
          metrics: {},
          timeline: [],
          shift: [],
          audio: null,
          analysis: {
            samples: 200,
            distance_mm: 0,
            pre_shot_coverage_pct: 100,
            raw_path_1s_mm: 0,
            raw_speed_1s_mm_s: 0,
            average_aim_x_mm: 0,
            average_aim_y_mm: 0,
            release_deviation_mm: 0,
          },
        },
      });
    }
    return route.fulfill({
      json: {
        snapshot: {
          session_id: id,
          status: 'ended',
          title: sessionsById[id].title,
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
          elapsed_us: 30_000_000,
          shots,
        },
        target,
        analysis,
        started_utc: '2026-11-20T10:00:00Z',
        updated_utc: '2026-11-20T10:00:30Z',
        timing: {
          duration_s: 20,
          average_interval_s: null,
          interval_sd_s: null,
          interval_stability_pct: null,
          intervals_s: [],
        },
      },
    });
  });
}

test('FR-DATA-004 FR-REP-007 History exports the shots CSV, the summary and the target SVG', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await mockHistory(page);
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: /Compare fixture A/ }).click();
  const menu = page.locator('.history-session-actions').getByLabel('Export');
  await expect(menu.locator('option')).toHaveText([
    'Choose a file',
    'Shots (CSV)',
    'Trace (CSV)',
    'Shots (CSV, decimal comma)',
    'Trace (CSV, decimal comma)',
    'Summary (JSON)',
    'Target (PNG)',
    'Target (SVG)',
    'Session file (.oosst)',
    'Report (PDF)',
  ]);
  const save = async (label: string) => {
    const [file] = await Promise.all([page.waitForEvent('download'), menu.selectOption({ label })]);
    const path = await file.path();
    return { name: file.suggestedFilename(), text: readFileSync(path, 'utf8') };
  };
  const shots = await save('Shots (CSV)');
  expect(shots.name).toBe('Compare_fixture_A-shots.csv');
  const lines = shots.text.split('\r\n');
  expect(
    lines[0].startsWith('session_id,date,shooter,discipline,phase,series,number,kind,status,t_s,x_mm,y_mm'),
  ).toBe(true);
  // Header, 5 shots and the empty part after the last CRLF.
  expect(lines).toHaveLength(7);
  expect(lines[1]).toContain(',10,10.1,false,false');
  // A spreadsheet of a region with a decimal comma.
  const comma = await save('Shots (CSV, decimal comma)');
  expect(comma.name).toBe('Compare_fixture_A-shots.csv');
  expect(comma.text.startsWith('\ufeffsession_id;date;')).toBe(true);
  expect(comma.text.split('\r\n')[1]).toContain(';10;10,1;false;false');
  const summary = await save('Summary (JSON)');
  const parsed = JSON.parse(summary.text) as { schema: string; shots: { score_tenths: number }[] };
  expect(parsed.schema).toBe('oosst.summary.v1');
  expect(parsed.shots.map((shot) => shot.score_tenths)).toEqual([101, 102, 103, 104, 105]);
  // Without a selected shot, the trace has every valid shot.
  await page.getByRole('button', { name: 'Shot group' }).click();
  const all = await save('Trace (CSV)');
  expect(
    new Set(
      all.text
        .split('\r\n')
        .slice(1, -1)
        .map((row) => row.split(',')[0]),
    ),
  ).toEqual(new Set(['1', '2', '3', '4', '5']));
  // A selected shot gives the trace of that shot only.
  await page.getByRole('button', { name: 'Replay shot 3', exact: true }).click();
  const one = await save('Trace (CSV)');
  expect(
    new Set(
      one.text
        .split('\r\n')
        .slice(1, -1)
        .map((row) => row.split(',')[0]),
    ),
  ).toEqual(new Set(['3']));
  const svg = await save('Target (SVG)');
  expect(svg.name).toBe('Compare_fixture_A-target.svg');
  expect(svg.text.match(/<circle [^>]*r="2.25" fill="#999999"/g)).toHaveLength(5);
  const png = await Promise.all([
    page.waitForEvent('download'),
    menu.selectOption({ label: 'Target (PNG)' }),
  ]);
  expect(png[0].suggestedFilename()).toBe('Compare_fixture_A-target.png');
});

test('FR-DATA-005 History exports a session file and imports it with the conflict prompt', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await mockHistory(page);
  // The session file routes are mocked, so the shared library does not change.
  const file = Buffer.from('SQLite format 3\0fixture');
  const calls: string[] = [];
  await page.route(/\/export\.oosst$/, (route) =>
    route.fulfill({
      body: file,
      headers: { 'content-type': 'application/vnd.sqlite3' },
    }),
  );
  await page.route(/\/api\/v1\/history\/import/, (route) => {
    const choice = new URL(route.request().url()).searchParams.get('on_conflict');
    calls.push(choice ?? 'first');
    if (choice === 'copy') return route.fulfill({ json: { status: 'copied', id: 'compare-b' } });
    if (choice !== 'replace')
      return route.fulfill({
        status: 409,
        json: {
          error: {
            code: 'conflict',
            message: 'The library has this session with other content',
            details: {
              id: 'compare-a',
              stored: { title: 'Renamed', started_utc: '2026-11-20T10:00:00Z' },
              file: { title: 'Compare fixture A', started_utc: '2026-11-20T10:00:00Z' },
            },
          },
        },
      });
    return route.fulfill({ json: { status: 'replaced', id: 'compare-a' } });
  });
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: /Compare fixture A/ }).click();
  const menu = page.locator('.history-session-actions').getByLabel('Export');
  const [download] = await Promise.all([
    page.waitForEvent('download'),
    menu.selectOption({ label: 'Session file (.oosst)' }),
  ]);
  expect(download.suggestedFilename()).toBe('Compare_fixture_A-session.oosst');
  expect(readFileSync(await download.path()).equals(file)).toBe(true);
  // Import: the conflict asks Replace, Copy or Cancel (Q-DATA-12).
  const importFile = () =>
    page.getByLabel('Import session file').setInputFiles({
      name: 'session.oosst',
      mimeType: 'application/vnd.sqlite3',
      buffer: file,
    });
  await importFile();
  const prompt = page.getByRole('dialog', { name: 'Session conflict' });
  await expect(prompt).toContainText('Stored: Renamed');
  await expect(prompt).toContainText('File: Compare fixture A');
  await expect(prompt.getByRole('button')).toHaveText(['Cancel', 'Copy', 'Replace']);
  await prompt.getByRole('button', { name: 'Replace' }).click();
  await expect(prompt).toHaveCount(0);
  const status = page.locator('.session-import [role="status"]');
  await expect(status).toHaveText('The session file is imported.');
  expect(calls).toEqual(['first', 'replace']);
  // Copy imports the file as a new session and selects it.
  await importFile();
  await prompt.getByRole('button', { name: 'Copy' }).click();
  await expect(prompt).toHaveCount(0);
  await expect(status).toHaveText('The session file is imported as a new session.');
  await expect(page.getByRole('button', { name: /Compare fixture B/ })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  expect(calls).toEqual(['first', 'replace', 'first', 'copy']);
  // Cancel changes nothing.
  await importFile();
  await prompt.getByRole('button', { name: 'Cancel' }).click();
  await expect(prompt).toHaveCount(0);
  expect(calls).toEqual(['first', 'replace', 'first', 'copy', 'first']);
});

test('FR-PAR-015 History downloads a PDF report with the selected sections', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.addInitScript(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await mockHistory(page);
  await page.route(/\/api\/v1\/sessions\/compare-a\/annotations/, (route) =>
    route.fulfill({
      json: [{ id: 'n1', session_id: 'compare-a', text: 'Steady hold', client_name: 'Coach' }],
    }),
  );
  await page.goto('/');
  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByRole('button', { name: /Compare fixture A/ }).click();
  await page.locator('.history-session-actions').getByLabel('Export').selectOption({ label: 'Report (PDF)' });
  const dialog = page.getByRole('dialog', { name: 'PDF report' });
  await expect(dialog.getByRole('checkbox')).toHaveCount(5);
  await dialog.getByLabel('Graphs').uncheck();
  const [file] = await Promise.all([
    page.waitForEvent('download'),
    dialog.getByRole('button', { name: 'Download PDF' }).click(),
  ]);
  expect(file.suggestedFilename()).toBe('Compare_fixture_A-report.pdf');
  const text = readFileSync(await file.path(), 'latin1');
  expect(text.startsWith('%PDF-1.4')).toBe(true);
  expect(text).toContain('(General information) Tj');
  expect(text).toContain('(All shots on one target) Tj');
  expect(text).toContain('(Coach: Steady hold) Tj');
  expect(text).not.toContain('(Score trend) Tj');
  await expect(dialog).toHaveCount(0);
  // The choice is a view setting of this browser.
  expect(
    await page.evaluate(() => localStorage.getItem('oosst.v1.view.history.report_sections')),
  ).not.toContain('graphs');
  // FR-UI-003: Ctrl+P in History opens the same dialog.
  await page.locator('body').click({ position: { x: 5, y: 300 } });
  await page.keyboard.press('Control+P');
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toHaveCount(0);
});
