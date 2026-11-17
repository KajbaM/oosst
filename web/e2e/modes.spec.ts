import { randomUUID } from 'node:crypto';
import type { APIRequestContext, Page } from '@playwright/test';
import { expect, test } from '@playwright/test';

// Mode views against the simulator station (FR-LIVE-005, FR-MOD-006,
// FR-MOD-007). Each test imports a short custom preset through the
// presets API, so the test takes seconds and not the ISSF durations
// (design decision 8). These tests run in their own project, because a
// session of a parallel test replaces the session of the test.

interface RuntimeSnapshot {
  session_id: string | null;
  status: string;
  shots: { kind?: string; status?: string; display_number?: number | null }[];
  elimination_points?: number[];
}

type Phase = Record<string, unknown>;

/** Imports a preset with the phases `phases` and returns its id. */
async function importPreset(request: APIRequestContext, name: string, phases: Phase[]): Promise<string> {
  const response = await request.post('/api/v1/presets/import', {
    data: {
      schema: 'oosst.preset.v1',
      id: 'short_copy',
      name,
      discipline: '*',
      scoring_totals: 'decimal',
      start: 'auto',
      pause_stops_timer: true,
      auto_end: true,
      phases,
    },
  });
  expect(response.status(), await response.text()).toBe(201);
  return ((await response.json()) as { id: string }).id;
}

/** Ends any open session, then starts a simulator session with `preset`. */
async function startSession(request: APIRequestContext, title: string, preset: string) {
  await request.post('/api/v1/session/action', { data: { name: 'session.end' } });
  const created = await request.post('/api/v1/session', {
    data: { title, target_id: 'issf_10m_air_pistol', input_mode: 'simulator', preset },
  });
  expect(created.ok(), await created.text()).toBe(true);
  expect(((await created.json()) as RuntimeSnapshot).status).toBe('running');
}

async function runtimeSnapshot(request: APIRequestContext): Promise<RuntimeSnapshot> {
  return (await (await request.get('/api/v1/session')).json()) as RuntimeSnapshot;
}

async function action(request: APIRequestContext, name: string, args: Record<string, unknown> = {}) {
  const response = await request.post('/api/v1/session/action', { data: { name, args } });
  expect(response.ok(), await response.text()).toBe(true);
}

/** Simulated shots until `count` valid match shots exist. */
async function matchShotsUntil(request: APIRequestContext, count: number) {
  await expect
    .poll(
      async () => {
        await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
        const shots = (await runtimeSnapshot(request)).shots;
        return shots.filter((shot) => shot.kind === 'match' && shot.status === 'valid').length;
      },
      { timeout: 60_000, intervals: [250] },
    )
    .toBeGreaterThanOrEqual(count);
}

async function openLive(page: Page) {
  await page.goto('/');
  await expect(page.getByText('STATION CONNECTED')).toBeVisible();
}

const matchPhase = (durationS: number, maxShots: number): Phase => ({
  kind: 'match',
  label: 'Short match',
  shot_kind: 'match',
  duration_s: durationS,
  max_shots: maxShots,
  series_size: 5,
  accept_shots: true,
  windows: null,
  end_when: ['time', 'shots', 'manual'],
  out_of_window_policy: 'flag',
  signals: [],
});

test('FR-LIVE-005 timer bar shows tenths, remaining shots and the window state', async ({
  page,
  request,
}) => {
  test.setTimeout(90_000);
  const preset = await importPreset(request, 'Short timer', [
    matchPhase(15, 5),
    {
      kind: 'timed_series',
      label: 'Short series',
      shot_kind: 'match',
      duration_s: null,
      max_shots: null,
      series_size: 5,
      accept_shots: true,
      windows: {
        type: 'series',
        count: 1,
        shots: 5,
        ready_s: 3,
        attention_delay_s: 1,
        open_s: 4,
        between_s: 1,
      },
      end_when: ['time'],
      out_of_window_policy: 'flag',
      signals: [],
    },
  ]);
  await openLive(page);
  await startSession(request, 'Timer bar', preset);
  const bar = page.getByRole('timer', { name: 'Phase timer' });
  await expect(bar.getByTestId('timer-phase')).toHaveText('Short match');
  const countdown = bar.getByTestId('timer-countdown');
  // At 10 s or more the countdown is mm:ss. Under 10 s it shows tenths.
  await expect(countdown).toHaveText(/^00:1\d$/);
  await expect(countdown).toHaveText(/^0\d\.\d$/, { timeout: 10_000 });
  const first = await countdown.textContent();
  await expect(countdown).not.toHaveText(first ?? '');
  // The remaining shots come from the core quota.
  const shotsLeft = bar.getByTestId('timer-shots');
  await expect
    .poll(async () => {
      const shots = (await runtimeSnapshot(request)).shots;
      const used = shots.filter((shot) => shot.kind === 'match' && shot.status === 'valid').length;
      return (await shotsLeft.textContent()) === `Shots left: ${5 - used}`;
    })
    .toBe(true);
  // Distance mode keeps the timer bar and the countdown.
  await page.keyboard.press('F2');
  await expect(page.locator('main.distance-mode')).toBeVisible();
  await expect(bar).toBeVisible();
  await expect(countdown).toBeVisible();
  // The windowed phase shows the window state: closed, then open.
  await action(request, 'session.phase.next');
  await expect(bar.getByTestId('timer-phase')).toHaveText('Short series');
  const windowState = bar.getByTestId('timer-window');
  await expect(bar).toHaveAttribute('data-window', 'closed');
  await expect(windowState).toHaveText(/^Window closed · 0\d\.\d$/);
  await expect(bar).toHaveAttribute('data-window', 'open', { timeout: 6_000 });
  await expect(windowState).toHaveText(/^Window open · 0\d\.\d$/);
  await page.keyboard.press('F2');
  await action(request, 'session.end');
});

test('FR-MOD-006 final shows elimination markers', async ({ page, request }) => {
  test.setTimeout(90_000);
  const preset = await importPreset(request, 'Short final', [
    {
      kind: 'final_stage',
      label: 'Short elimination stage',
      shot_kind: 'match',
      duration_s: null,
      max_shots: null,
      series_size: 1,
      accept_shots: true,
      windows: {
        type: 'final_series',
        load_to_start_s: 1,
        between_s: 1,
        stages: [
          { shots: 1, time_s: 60 },
          { shots: 1, time_s: 60 },
        ],
        elimination_after_shots: [1],
      },
      end_when: ['shots'],
      out_of_window_policy: 'flag',
      signals: [],
    },
  ]);
  await openLive(page);
  await startSession(request, 'Elimination markers', preset);
  await matchShotsUntil(request, 1);
  await expect.poll(async () => (await runtimeSnapshot(request)).elimination_points).toEqual([1]);
  const label = 'Elimination point after shot 1';
  const strip = page.getByLabel('Series strip');
  const table = page.locator('.shots-section .table-scroll tbody');
  await expect(strip.getByRole('img', { name: label })).toBeVisible();
  await expect(table.locator('tr.elimination-row')).toHaveText(label);
  // A reload takes the markers from the snapshot (design decision 9).
  await page.reload();
  await expect(strip.getByRole('img', { name: label })).toBeVisible();
  await expect(table.locator('tr.elimination-row')).toHaveText(label);
  await action(request, 'session.end');
});

test('FR-MOD-007 summary and History show the conformity reasons', async ({ page, request }) => {
  test.setTimeout(90_000);
  const preset = await importPreset(request, 'Short conformity', [matchPhase(60, 5)]);
  const title = `Conformity ${randomUUID().slice(0, 8)}`;
  await openLive(page);
  await startSession(request, title, preset);
  await page.getByRole('button', { name: 'Pause session' }).click();
  await expect(page.getByText('PAUSED')).toBeVisible();
  await page.getByRole('button', { name: 'Resume' }).click();
  await expect(page.getByText('RUNNING')).toBeVisible();
  await action(request, 'timer.extend', { seconds: 10 });
  page.on('dialog', (dialog) => void dialog.accept());
  await page.getByRole('button', { name: 'End session' }).click();
  const summary = page.getByRole('dialog', { name: 'End of session summary' });
  const reasons = ['Paused in a timed match phase', 'Time extended in a match phase'];
  const flag = summary.getByRole('region', { name: 'ISSF conformity' });
  await expect(flag).toContainText('Not ISSF-conform');
  await expect(flag.getByRole('listitem')).toHaveText(reasons);
  await summary.getByRole('button', { name: 'Keep session' }).click();
  // The History reads the stored summary.
  await page.getByRole('tab', { name: 'History' }).click();
  await page.locator('button.history-session').filter({ hasText: title }).click();
  const stored = page
    .getByRole('region', { name: 'Session analysis' })
    .getByRole('region', { name: 'ISSF conformity' });
  await expect(stored).toContainText('Not ISSF-conform');
  await expect(stored.getByRole('listitem')).toHaveText(reasons);
});

/**
 * Series cues: voice ready at the start, voice attention at 2 s, light
 * green and beep short at 3 s (window open), light red at 5 s (close).
 */
const shortCueSeries: Phase = {
  kind: 'timed_series',
  label: 'Short cue series',
  shot_kind: 'match',
  duration_s: null,
  max_shots: null,
  series_size: 5,
  accept_shots: true,
  windows: {
    type: 'series',
    count: 1,
    shots: 5,
    ready_s: 2,
    attention_delay_s: 1,
    open_s: 2,
    between_s: 1,
  },
  end_when: ['time'],
  out_of_window_policy: 'flag',
  signals: [],
};

/** Scheduled cue times of one page, by cue key (FR-MOD-004). */
async function scheduledCues(page: Page): Promise<Map<string, { stationUs: number; epochMs: number }>> {
  const items = await page
    .getByTestId('cue-schedule')
    .locator('li')
    .evaluateAll((nodes) =>
      nodes.map((node) => ({
        key: node.getAttribute('data-key') ?? '',
        stationUs: Number(node.getAttribute('data-station-us')),
        epochMs: Number(node.getAttribute('data-epoch-ms')),
      })),
    );
  return new Map(items.map((item) => [item.key, { stationUs: item.stationUs, epochMs: item.epochMs }]));
}

test('FR-MOD-004 two clients schedule one cue within 20 ms', async ({ browser, request }) => {
  test.setTimeout(90_000);
  const preset = await importPreset(request, 'Short cues', [shortCueSeries]);
  const contexts = await Promise.all([browser.newContext(), browser.newContext()]);
  const pages = await Promise.all(contexts.map((context) => context.newPage()));
  await Promise.all(pages.map((page) => openLive(page)));
  await startSession(request, 'Cue sync', preset);
  // Each client shows the light frame of the window open.
  for (const page of pages) {
    await expect(page.getByTestId('light-frame')).toHaveAttribute('data-colour', 'green', {
      timeout: 10_000,
    });
  }
  // The ±20 ms rule applies to beeps and light frames, not to voice cues (design decision 2).
  const sent = ['green', 'short', 'red'];
  await expect
    .poll(async () => {
      const [first, second] = await Promise.all(pages.map((page) => scheduledCues(page)));
      return sent.filter((value) =>
        [...first.keys()].some((key) => key.endsWith(`|${value}`) && second.has(key)),
      );
    })
    .toEqual(sent);
  const [first, second] = await Promise.all(pages.map((page) => scheduledCues(page)));
  for (const [key, one] of first) {
    const other = second.get(key);
    if (!other) continue;
    // The scheduled play times on the station clock differ by 20 ms or less.
    expect(Math.abs(one.stationUs - other.stationUs), key).toBeLessThanOrEqual(20_000);
    // Both pages run on this computer, so the wall clocks agree too.
    expect(Math.abs(one.epochMs - other.epochMs), key).toBeLessThanOrEqual(20);
    // The cue time is the session time of the cue on the station clock.
    expect(Number.isFinite(one.stationUs) && one.stationUs > 0, key).toBe(true);
  }
  await action(request, 'session.end');
  await Promise.all(contexts.map((context) => context.close()));
});

/** The output of each scheduled cue of one page, by cue value (FR-MOD-004). */
async function cueOutputs(page: Page): Promise<Record<string, string>> {
  const items = await page
    .getByTestId('cue-schedule')
    .locator('li')
    .evaluateAll((nodes) =>
      nodes.map((node) => [
        (node.getAttribute('data-key') ?? '').split('|')[2] ?? '',
        node.getAttribute('data-output') ?? '',
      ]),
    );
  return Object.fromEntries(items);
}

test('FR-MOD-004 visual and mute choices change only this client', async ({ browser, request }) => {
  test.setTimeout(90_000);
  const preset = await importPreset(request, 'Short cue choices', [shortCueSeries]);
  const contexts = await Promise.all([browser.newContext(), browser.newContext(), browser.newContext()]);
  const [play, visual, mute] = await Promise.all(contexts.map((context) => context.newPage()));
  // The mute page records each light frame or label that it shows.
  await mute.addInitScript(() => {
    const record = window as unknown as { signalShown: boolean };
    record.signalShown = false;
    new MutationObserver(() => {
      if (document.querySelector('[data-testid="light-frame"], [data-testid="signal-label"]')) {
        record.signalShown = true;
      }
    }).observe(document, { childList: true, subtree: true });
  });
  await Promise.all([play, visual, mute].map((page) => openLive(page)));
  // Each client changes only its own choice (view setting live.signals).
  await visual.getByLabel('Signals', { exact: true }).selectOption('visual');
  await mute.getByLabel('Signals', { exact: true }).selectOption('mute');
  await expect(play.getByLabel('Signals', { exact: true })).toHaveValue('play');
  expect(await visual.evaluate(() => localStorage.getItem('oosst.v1.view.live.signals'))).toBe('visual');
  expect(await mute.evaluate(() => localStorage.getItem('oosst.v1.view.live.signals'))).toBe('mute');
  expect(await play.evaluate(() => localStorage.getItem('oosst.v1.view.live.signals'))).toBeNull();

  await startSession(request, 'Cue choices', preset);
  // Visual only: the label of the voice cue, then the light frame with its label.
  await expect(visual.getByTestId('signal-label')).toHaveText('Attention', { timeout: 10_000 });
  await expect(visual.getByTestId('light-frame')).toHaveAttribute('data-colour', 'green', {
    timeout: 10_000,
  });
  await expect(visual.getByTestId('signal-label')).toHaveText('Green light');
  // The client with the default choice still plays the beep.
  await expect.poll(async () => (await cueOutputs(play)).short, { timeout: 10_000 }).toBe('sound');
  await expect.poll(async () => (await cueOutputs(visual)).red, { timeout: 10_000 }).toBe('visual');
  await expect.poll(async () => (await cueOutputs(mute)).red, { timeout: 10_000 }).toBe('none');
  expect((await cueOutputs(play)).green).toBe('visual');
  expect((await cueOutputs(visual)).short).toBe('none');
  // Mute: no output, and the page never showed a frame or a label.
  expect(new Set(Object.values(await cueOutputs(mute)))).toEqual(new Set(['none']));
  expect(await mute.evaluate(() => (window as unknown as { signalShown: boolean }).signalShown)).toBe(false);
  await expect(mute.getByTestId('light-frame')).toHaveCount(0);
  // The session can end on its own after the series, so the result is not checked.
  await request.post('/api/v1/session/action', { data: { name: 'session.end' } });
  await Promise.all(contexts.map((context) => context.close()));
});

/** A free phase with a manual end; `targetId` = undefined keeps the session target. */
const freePhase = (label: string, targetId?: string): Phase => ({
  kind: 'free',
  label,
  shot_kind: 'practice',
  duration_s: null,
  max_shots: null,
  series_size: 10,
  accept_shots: true,
  windows: null,
  end_when: ['manual'],
  out_of_window_policy: 'flag',
  signals: [],
  ...(targetId ? { target_id: targetId } : {}),
});

test('FR-MOD-008 swap dialog confirms the new target', async ({ page, request }) => {
  test.setTimeout(90_000);
  const preset = await importPreset(request, 'Short target swap', [
    freePhase('First target'),
    freePhase('Second target', 'issf_25m_rapid_fire_pistol'),
  ]);
  await openLive(page);
  await startSession(request, 'Target swap', preset);
  const dialog = page.getByRole('dialog', { name: 'Target change' });
  await expect(dialog).toHaveCount(0);
  await action(request, 'session.phase.next');
  // The break shows the swap dialog. The simulator scale applies, so Confirm is enabled.
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText('Replace the target face with the 25 m Rapid Fire Pistol target face.');
  await expect(dialog).toContainText('The simulator scale applies.');
  await expect(dialog.getByRole('button', { name: 'Re-lock scale' })).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: 'Skip' })).toBeEnabled();
  await dialog.getByRole('button', { name: 'Confirm' }).click();
  // The next phase starts on the new target.
  await expect(dialog).toHaveCount(0);
  const bar = page.getByRole('timer', { name: 'Phase timer' });
  await expect(bar.getByTestId('timer-phase')).toHaveText('Second target');
  const snapshot = (await runtimeSnapshot(request)) as RuntimeSnapshot & { target_id: string };
  expect(snapshot.target_id).toBe('issf_25m_rapid_fire_pistol');
  await action(request, 'session.end');
});
