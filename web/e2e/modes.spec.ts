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

test('FR-TRK-006 five shots of a rapid-fire window need no target exit', async ({ page, request }) => {
  test.setTimeout(60_000);
  const preset = await importPreset(request, 'Short rapid fire', [
    {
      kind: 'timed_series',
      label: 'Rapid series',
      shot_kind: 'match',
      duration_s: null,
      max_shots: null,
      series_size: 5,
      accept_shots: true,
      // The simulated aim is on the target from the start for more than 5 s.
      windows: {
        type: 'series',
        count: 2,
        shots: 5,
        ready_s: 0,
        attention_delay_s: 1,
        open_s: 4,
        between_s: 30,
      },
      end_when: ['shots'],
      out_of_window_policy: 'reject',
      signals: [],
    },
  ]);
  await openLive(page);
  await startSession(request, 'Rapid fire', preset);
  await matchShotsUntil(request, 5);
  const shots = (await runtimeSnapshot(request)).shots as { t_us: number; episode_start_us: number }[];
  expect(shots).toHaveLength(5);
  expect(new Set(shots.map((shot) => shot.episode_start_us)).size).toBe(1);
  expect(shots[4].t_us - shots[0].t_us).toBeLessThan(4_000_000);
  // The live trace of the browser took each shot, not only the first one.
  const canvas = page.locator('canvas[data-trace-shot-us]').first();
  await expect(canvas).toHaveAttribute('data-trace-shot-us', String(shots[4].t_us));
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
  await expect(flag).toContainText('Does not conform to ISSF rules');
  await expect(flag.getByRole('listitem')).toHaveText(reasons);
  await summary.getByRole('button', { name: 'Keep session' }).click();
  // The History reads the stored summary.
  await page.getByRole('tab', { name: 'History' }).click();
  await page.locator('button.history-session').filter({ hasText: title }).click();
  const stored = page
    .getByRole('region', { name: 'Session analysis' })
    .getByRole('region', { name: 'ISSF conformity' });
  await expect(stored).toContainText('Does not conform to ISSF rules');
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

test('FR-MOD-004 NFR-LAT-006 two clients schedule one cue within 20 ms', async ({ browser, request }) => {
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
  // NFR-LAT-006: the ±20 ms rule applies to the beep and light cues. Voice
  // cues have a lower accuracy (speech synthesis start delay, ADR-015).
  const timed = [...first].filter(([key]) => sent.some((value) => key.endsWith(`|${value}`)));
  expect(timed.length).toBeGreaterThanOrEqual(sent.length);
  for (const [key, one] of timed) {
    const other = second.get(key);
    if (!other) continue;
    // The scheduled play times on the station clock differ by 20 ms or less.
    expect(Math.abs(one.stationUs - other.stationUs), key).toBeLessThanOrEqual(20_000);
    // Both pages run on this computer, so the wall clocks agree too.
    expect(Math.abs(one.epochMs - other.epochMs), key).toBeLessThanOrEqual(20);
    // The cue time is the session time of the cue on the station clock.
    expect(Number.isFinite(one.stationUs) && one.stationUs > 0, key).toBe(true);
  }
  // Cleanup: the timed series can end the session before this point.
  await request.post('/api/v1/session/action', { data: { name: 'session.end' } });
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
  const contexts = await Promise.all([1, 2, 3, 4].map(() => browser.newContext()));
  const [play, visual, mute, coach] = await Promise.all(contexts.map((context) => context.newPage()));
  // The spoken texts. The Coach page opens with the stored choice "mute".
  for (const page of [play, coach]) {
    await page.addInitScript(() => {
      const spoken: string[] = [];
      (window as unknown as { spoken: string[] }).spoken = spoken;
      SpeechSynthesis.prototype.speak = (utterance) => void spoken.push(utterance.text);
    });
  }
  await coach.addInitScript(() => localStorage.setItem('oosst.v1.view.live.signals', 'mute'));
  const spoken = (page: Page) => page.evaluate(() => (window as unknown as { spoken: string[] }).spoken);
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
  await coach.goto('/coach');
  await expect(coach.locator('[data-panel="session"]')).toBeVisible();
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
  // The choice also applies when the page opens at the Coach view.
  expect(await spoken(play)).toContain('Attention');
  expect(await spoken(coach)).toEqual([]);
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
  // The Live target shows the first shot, which is on the first face.
  await expect
    .poll(
      async () => {
        await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
        return (await runtimeSnapshot(request)).shots.length;
      },
      { timeout: 30_000, intervals: [250] },
    )
    .toBeGreaterThan(0);
  const drawn = async () =>
    ((await page.locator('canvas.target-canvas').getAttribute('data-shot-numbers')) ?? '').split(',');
  await expect.poll(drawn).toContain('1');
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
  // The shot of the first face is not on the new face.
  await expect.poll(drawn).not.toContain('1');
  await action(request, 'session.end');
});

// E2E-09 (docs/19 §2.6): the match presets against the simulator. The test
// takes each bundled preset from the presets API, makes its durations a few
// seconds long, and imports the copy (design decision 8). The phase
// structure, the end conditions and the target faces stay the same.

interface E2eShot {
  id: number;
  kind?: string;
  status?: string;
  out_of_window?: boolean;
  score_int: number;
  score_tenths: number;
  counted_int?: number;
  counted_tenths?: number;
  target_id?: string;
}

interface E2eSnapshot {
  session_id: string | null;
  status: string;
  target_id: string;
  shots: E2eShot[];
  rejections?: Record<string, number>;
  timer?: { label?: string | null; kind?: unknown; remaining_us?: number | null } | null;
  target_swap?: { from: string; to: string; scale: boolean } | null;
  summary?: { by_kind: Record<string, { total_int: number; out_of_window: number }> } | null;
}

async function e2eSnapshot(request: APIRequestContext): Promise<E2eSnapshot> {
  return (await (await request.get('/api/v1/session')).json()) as E2eSnapshot;
}

/**
 * Imports a short copy of the bundled preset `id`. `phases[i]` replaces
 * fields of phase i, and `windows` fields merge into the phase windows.
 * A countdown signal (`phase_end` with a negative offset) moves to 1 s
 * before the end, so it stays inside the short phase.
 */
async function importShortCopy(
  request: APIRequestContext,
  id: string,
  phases: (Phase & { windows?: Record<string, unknown> })[],
): Promise<string> {
  const bundled = (await (await request.get(`/api/v1/presets/${id}`)).json()) as Record<string, unknown> & {
    phases: Phase[];
  };
  expect(bundled.phases).toHaveLength(phases.length);
  const copy = {
    ...bundled,
    id: `short_${id}`,
    name: `Short ${String(bundled.name)}`,
    phases: bundled.phases.map((phase, index) => {
      const { windows, ...fields } = phases[index];
      const signals = (phase.signals as { at: string; offset_s: number }[]).map((signal) =>
        signal.at === 'phase_end' && signal.offset_s < 0 ? { ...signal, offset_s: -1 } : signal,
      );
      return {
        ...phase,
        ...fields,
        signals,
        windows: windows ? { ...(phase.windows as Record<string, unknown>), ...windows } : phase.windows,
      };
    }),
  };
  const response = await request.post('/api/v1/presets/import', { data: copy });
  expect(response.status(), await response.text()).toBe(201);
  return ((await response.json()) as { id: string }).id;
}

/** Creates a simulator session with a manual start, then starts it. */
async function startMatchSession(request: APIRequestContext, title: string, preset: string, target: string) {
  await request.post('/api/v1/session/action', { data: { name: 'session.end' } });
  const created = await request.post('/api/v1/session', {
    data: { title, target_id: target, input_mode: 'simulator', preset },
  });
  expect(created.ok(), await created.text()).toBe(true);
  // The bundled presets start manually.
  expect(((await created.json()) as E2eSnapshot).status).toBe('created');
  await action(request, 'session.start');
}

/**
 * Fires simulated shots until a shot that `match` accepts exists, and
 * returns it. The station can refuse a single simulated shot (aiming
 * gate), so the test fires again. An automatic simulated shot also
 * matches.
 */
async function fireUntil(request: APIRequestContext, match: (shot: E2eShot) => boolean): Promise<E2eShot> {
  let found: E2eShot | undefined;
  await expect
    .poll(
      async () => {
        await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
        found = (await e2eSnapshot(request)).shots.find(match);
        return found !== undefined;
      },
      { timeout: 15_000, intervals: [250] },
    )
    .toBe(true);
  return found as E2eShot;
}

/**
 * Waits for the automatic simulated shot while the window is closed. The
 * closed time (12 s) is longer than one simulator cycle (11 s), so one
 * automatic shot falls in it. The simulator fires it at the hold, so the
 * shot has a real score. The test fires no manual shot here, because a
 * manual shot can come while the simulated aim is off the target.
 */
async function outOfWindowShot(request: APIRequestContext): Promise<E2eShot> {
  let found: E2eShot | undefined;
  await expect
    .poll(
      async () => {
        found = (await e2eSnapshot(request)).shots.find(
          (shot) => shot.kind === 'match' && shot.out_of_window === true,
        );
        return found !== undefined;
      },
      { timeout: 15_000, intervals: [250] },
    )
    .toBe(true);
  return found as E2eShot;
}

test('E2E-09 match preset phases, time limits, flag and zero policies, 25 m target swap', async ({
  page,
  request,
}) => {
  test.setTimeout(180_000);
  const bar = page.getByRole('timer', { name: 'Phase timer' });
  const phase = bar.getByTestId('timer-phase');
  const summary = page.getByRole('dialog', { name: 'End of session summary' });
  await openLive(page);

  await test.step('10 m qualification: preparation and sighting, match, end on time', async () => {
    const preset = await importShortCopy(request, 'issf_10m_ap_qualification', [
      { duration_s: 6 },
      // The match is longer than one simulator cycle (11 s), so a match shot comes in time.
      { duration_s: 12 },
    ]);
    await startMatchSession(request, 'E2E-09 10 m qualification', preset, 'issf_10m_air_pistol');
    await expect(phase).toHaveText('Preparation & sighting');
    const limit = (await e2eSnapshot(request)).timer?.remaining_us ?? 0;
    expect(limit).toBeGreaterThan(0);
    expect(limit).toBeLessThanOrEqual(6_000_000);
    const sighter = await fireUntil(request, (shot) => shot.kind === 'sighter');
    expect(sighter.status).toBe('valid');
    // The time limit ends the phase. The test sends no phase command.
    await expect(phase).toHaveText('Match', { timeout: 10_000 });
    const match = await fireUntil(request, (shot) => shot.kind === 'match');
    expect(match.out_of_window).toBe(false);
    // The time limit of the last phase ends the session (auto_end).
    await expect(summary).toBeVisible({ timeout: 20_000 });
    expect((await e2eSnapshot(request)).status).toBe('ended');
    await summary.getByRole('button', { name: 'Keep session' }).click();
  });

  await test.step('25 m precision stage: dry preparation, sighting, zero policy, end', async () => {
    // The bundled stage uses `flag`. This copy uses `zero` (the ISSF behaviour, docs/12 §3.1).
    const preset = await importShortCopy(request, 'issf_25m_pistol_precision_stage', [
      { duration_s: 3 },
      { windows: { ready_s: 1, attention_delay_s: 1, open_s: 2, between_s: 0 } },
      {
        max_shots: 5,
        out_of_window_policy: 'zero',
        windows: { count: 1, ready_s: 11, attention_delay_s: 1, open_s: 2, between_s: 0 },
      },
    ]);
    await startMatchSession(request, 'E2E-09 25 m precision stage', preset, 'issf_25m_precision_pistol');
    await expect(phase).toHaveText('Preparation (dry only)');
    // The preparation accepts no shot.
    await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
    await expect
      .poll(async () => (await e2eSnapshot(request)).rejections?.phase_closed ?? 0)
      .toBeGreaterThan(0);
    expect((await e2eSnapshot(request)).shots).toHaveLength(0);
    await expect(phase).toHaveText('Sighting series', { timeout: 10_000 });
    // The window schedule of the sighting series ends the phase.
    await expect(phase).toHaveText('Precision stage', { timeout: 10_000 });
    await expect(bar).toHaveAttribute('data-window', 'closed');
    // A shot before the window opens is valid and shows its score, but counts 0.
    const zeroed = await outOfWindowShot(request);
    expect(zeroed.status).toBe('valid');
    expect(zeroed.score_tenths).toBeGreaterThan(0);
    expect(zeroed.counted_int).toBe(0);
    expect(zeroed.counted_tenths).toBe(0);
    await expect(summary).toBeVisible({ timeout: 20_000 });
    const ended = await e2eSnapshot(request);
    expect(ended.status).toBe('ended');
    const matchShots = ended.shots.filter((shot) => shot.kind === 'match' && shot.status === 'valid');
    const counted = matchShots.reduce((sum, shot) => sum + (shot.counted_int ?? 0), 0);
    expect(ended.summary?.by_kind.match.total_int).toBe(counted);
    expect(ended.summary?.by_kind.match.out_of_window).toBeGreaterThanOrEqual(1);
    await expect(
      summary.locator('.summary-counts div').filter({ hasText: 'Out of window' }).locator('dd'),
    ).not.toHaveText('0');
    await summary.getByRole('button', { name: 'Keep session' }).click();
  });

  await test.step('25 m full match: flag policy and the target-swap break', async () => {
    const preset = await importShortCopy(request, 'issf_25m_pistol_full', [
      { duration_s: 2 },
      { windows: { ready_s: 1, attention_delay_s: 1, open_s: 2, between_s: 0 } },
      { max_shots: 5, windows: { count: 1, ready_s: 11, attention_delay_s: 1, open_s: 2, between_s: 0 } },
      { duration_s: 2 },
      {
        max_shots: 1,
        windows: { shots_per_series: 1, hidden_s: 1, visible_s: 1, ready_s: 1, attention_delay_s: 1 },
      },
      {
        max_shots: 5,
        windows: {
          series: 1,
          hidden_s: 1,
          visible_s: 1,
          ready_s: 1,
          attention_delay_s: 1,
          between_series_s: 0,
        },
      },
    ]);
    await startMatchSession(request, 'E2E-09 25 m full match', preset, 'issf_25m_precision_pistol');
    await expect(phase).toHaveText('Precision stage', { timeout: 15_000 });
    await expect(bar).toHaveAttribute('data-window', 'closed');
    // The bundled `flag` policy: the shot is valid and counts with its real score.
    const flagged = await outOfWindowShot(request);
    expect(flagged.status).toBe('valid');
    expect(flagged.score_tenths).toBeGreaterThan(0);
    expect(flagged.target_id).toBe('issf_25m_precision_pistol');
    expect(flagged.counted_int).toBe(flagged.score_int);
    expect(flagged.counted_tenths).toBe(flagged.score_tenths);
    // The end of the precision stage starts the target-swap break.
    const dialog = page.getByRole('dialog', { name: 'Target change' });
    await expect(dialog).toBeVisible({ timeout: 15_000 });
    const swap = await e2eSnapshot(request);
    expect(swap.timer?.kind).toBe('target_swap');
    expect(swap.target_swap).toMatchObject({
      from: 'issf_25m_precision_pistol',
      to: 'issf_25m_rapid_fire_pistol',
      scale: true,
    });
    await expect(dialog).toContainText(
      'Replace the target face with the 25 m Rapid Fire Pistol target face.',
    );
    // The client schedules the voice cue `change_target`.
    await expect
      .poll(async () =>
        (
          await page
            .getByTestId('cue-schedule')
            .locator('li')
            .evaluateAll((nodes) => nodes.map((node) => node.getAttribute('data-key') ?? ''))
        ).some((key) => key.endsWith('|change_target')),
      )
      .toBe(true);
    const before = Math.max(...swap.shots.map((shot) => shot.id));
    await dialog.getByRole('button', { name: 'Confirm' }).click();
    await expect(dialog).toHaveCount(0);
    await expect(phase).toHaveText('Preparation (dry only)');
    expect((await e2eSnapshot(request)).target_id).toBe('issf_25m_rapid_fire_pistol');
    // Each shot after the swap stores the new target.
    await expect(phase).toHaveText('Sighting series (duel)', { timeout: 10_000 });
    const rapid = await fireUntil(request, (shot) => shot.id > before);
    expect(rapid.target_id).toBe('issf_25m_rapid_fire_pistol');
    await expect(phase).toHaveText('Rapid (duel) stage', { timeout: 15_000 });
    await fireUntil(request, (shot) => shot.id > before && shot.kind === 'match');
    await expect(summary).toBeVisible({ timeout: 30_000 });
    const ended = await e2eSnapshot(request);
    expect(ended.status).toBe('ended');
    for (const shot of ended.shots) {
      expect(shot.target_id, `shot ${shot.id}`).toBe(
        shot.id > before ? 'issf_25m_rapid_fire_pistol' : 'issf_25m_precision_pistol',
      );
    }
    // Each target has its own group (FR-MET-004).
    await expect(summary.locator('tr[data-scope="session"] td:first-child')).toHaveText([
      'Session, 25 m Precision / 50 m Pistol target (ISSF)',
      'Session, 25 m Rapid Fire Pistol (ISSF)',
    ]);
    await summary.getByRole('button', { name: 'Keep session' }).click();
  });
});

/** Sends `sim.shot` until the session has `count` shots of `kind`. */
async function simShotsUntil(request: APIRequestContext, kind: string, count: number) {
  await expect
    .poll(
      async () => {
        await request.post('/api/v1/session/action', { data: { name: 'sim.shot' } });
        return (await runtimeSnapshot(request)).shots.filter((shot) => shot.kind === kind).length;
      },
      { timeout: 60_000, intervals: [250] },
    )
    .toBeGreaterThanOrEqual(count);
}

test('FR-LIVE-006 FR-SES-005 Next phase ends the sighting phase and starts the match', async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  const preset = await importPreset(request, 'Sighting then match', [
    {
      ...matchPhase(600, 0),
      kind: 'preparation_sighting',
      label: 'Short sighting',
      shot_kind: 'sighter',
      max_shots: null,
      end_when: ['time', 'manual'],
    },
    matchPhase(600, 10),
  ]);
  await openLive(page);
  await startSession(request, 'Next phase', preset);
  const phase = page.getByRole('timer', { name: 'Phase timer' }).getByTestId('timer-phase');
  await expect(phase).toHaveText('Short sighting');
  await simShotsUntil(request, 'sighter', 1);
  const next = page.getByRole('button', { name: 'Next phase' });
  await next.click();
  await expect(phase).toHaveText('Short match');
  await simShotsUntil(request, 'match', 1);
  const shots = (await runtimeSnapshot(request)).shots;
  // The sighters and the match shots have their own numbers.
  expect(shots.find((shot) => shot.kind === 'sighter')?.display_number).toBe(1);
  expect(shots.find((shot) => shot.kind === 'match')?.display_number).toBe(1);
  await action(request, 'session.end');
});

test('FR-LIVE-006 FR-SES-005 the sighter toggle of free training marks the next shots', async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  await openLive(page);
  await startSession(request, 'Sighter toggle', 'free_training');
  const off = page.getByRole('button', { name: 'Sighters off' });
  await expect(off).toHaveAttribute('aria-pressed', 'false');
  await off.click();
  const on = page.getByRole('button', { name: 'Sighters on' });
  await expect(on).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByText('SIGHTERS', { exact: true })).toBeVisible();
  await simShotsUntil(request, 'sighter', 1);
  await on.click();
  await expect(off).toBeVisible();
  const sighters = (await runtimeSnapshot(request)).shots.filter((shot) => shot.kind === 'sighter').length;
  await simShotsUntil(request, 'practice', 1);
  const shots = (await runtimeSnapshot(request)).shots;
  expect(shots.filter((shot) => shot.kind === 'sighter')).toHaveLength(sighters);
  await action(request, 'session.end');
});

// The Live view of an open page shows an edited custom target in the next session.
test('FR-LIVE-001 an edited custom target shows its new face in the next session', async ({
  page,
  request,
}) => {
  const definition = (await (await request.get('/api/v1/targets/issf_10m_air_pistol')).json()) as object;
  const imported = await request.post('/api/v1/targets/import', {
    data: { ...definition, name: `Edited face ${randomUUID().slice(0, 8)}` },
  });
  expect(imported.ok(), await imported.text()).toBe(true);
  const { id } = (await imported.json()) as { id: string };
  const run = async () => {
    const created = await request.post('/api/v1/session', {
      data: { title: 'Edited face', target_id: id, input_mode: 'simulator' },
    });
    expect(created.ok(), await created.text()).toBe(true);
  };
  const end = () => request.post('/api/v1/session/action', { data: { name: 'session.end' } });

  await run();
  await page.goto('/');
  await page.getByLabel('Zoom mode').selectOption('fit_scoring');
  const canvas = page.locator('canvas[data-zoom-mode="fit_scoring"]');
  await expect(canvas).toBeVisible();
  /** The part of dark pixels in the canvas. */
  const dark = () =>
    canvas.evaluate((element: HTMLCanvasElement) => {
      const { data } = element.getContext('2d')!.getImageData(0, 0, element.width, element.height);
      let count = 0;
      for (let at = 0; at < data.length; at += 4)
        if (data[at + 3] > 200 && data[at] + data[at + 1] + data[at + 2] < 150) count += 1;
      return count / (element.width * element.height);
    });
  await expect.poll(dark).toBeGreaterThan(0.02);
  const before = await dark();

  await end();
  // The black becomes smaller; the rings, and so the scale, stay.
  const edited = await request.patch(`/api/v1/targets/${id}`, { data: { black: { diameter_mm: 20 } } });
  expect(edited.ok(), await edited.text()).toBe(true);
  await run();
  await expect.poll(dark).toBeLessThan(before / 2);

  await end();
  expect((await request.delete(`/api/v1/targets/${id}`)).status()).toBe(204);
});
