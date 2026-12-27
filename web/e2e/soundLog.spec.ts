import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext, type Locator, type Page } from '@playwright/test';
import { stopStation } from './stationProcess';
import { practiceAppSettings } from './appSettings';

// The sound event log panel of the Coach view (FR-COACH-006) and E2E-14
// (FR-SHOT-010, docs/19 §2). The tests start their own simulator station
// with the scenario `testdata/scenarios/e2e_neighbour_handling.json`: own
// dry-fire shots, a camera session and a simulated microphone. The test
// injects a quieter neighbour shot in a hold and handling noise while the
// gun points away from the target. The two tests share one session, so
// they run in series.
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 600;
const base = `http://127.0.0.1:${port}`;
const scenario = join(process.cwd(), '..', 'testdata', 'scenarios', 'e2e_neighbour_handling.json');
const folder = join(tmpdir(), `oosst-e2e-sound-${randomUUID()}`);

interface SoundEvent {
  id: number;
  t_us: number;
  accepted: boolean;
  reason: string | null;
  shot_id: number | null;
  x_mm: number | null;
  promoted?: boolean;
  t_onset_us?: number;
}

interface SessionState {
  session_id: string | null;
  shots: { id: number; t_us: number; status: string; source?: string }[];
  sound_events?: SoundEvent[];
  audit?: { action: string; shot_id: number }[];
}

let station: ChildProcess | null = null;
let page: Page;
/** The ids of the sound events of the injected sounds (E2E-14). */
let injected: { neighbour: number; handling: number } | null = null;

test.describe.configure({ mode: 'serial' });

test.beforeAll(async ({ request, browser }) => {
  mkdirSync(folder, { recursive: true });
  station = spawn(
    join(process.cwd(), '..', 'target', 'debug', 'oosst-station'),
    ['--no-open', '--port', String(port), '--simulate', scenario],
    {
      env: {
        ...process.env,
        OOSST_PORT: String(port),
        OOSST_HISTORY_PATH: join(folder, 'oosst.db'),
        OOSST_SETTINGS_PATH: join(folder, 'settings.json'),
        OOSST_APP_SETTINGS_PATH: practiceAppSettings(join(folder, 'app.json')),
      },
      stdio: 'ignore',
    },
  );
  await expect
    .poll(async () => (await request.get(`${base}/api/v1/info`).catch(() => null))?.ok() ?? false, {
      timeout: 30_000,
    })
    .toBe(true);
  page = await browser.newPage();
});

test.afterAll(async () => {
  await page?.close();
  await stopStation(station, folder);
  station = null;
});

async function json<T>(request: APIRequestContext, path: string): Promise<T> {
  const response = await request.get(`${base}${path}`);
  expect(response.ok(), path).toBe(true);
  return (await response.json()) as T;
}

const session = (request: APIRequestContext) => json<SessionState>(request, '/api/v1/session');
const simulatorNow = async (request: APIRequestContext) =>
  (await json<{ now_us: number }>(request, '/api/v1/simulator')).now_us;

/** Injects one simulator event at scenario time `atUs` and gives its time. */
async function inject(request: APIRequestContext, event: object, atUs: number): Promise<number> {
  const delayUs = atUs - (await simulatorNow(request));
  expect(delayUs, 'the event time is too near').toBeGreaterThan(200_000);
  const response = await request.post(`${base}/api/v1/simulator/events`, {
    data: { ...event, t_s: delayUs / 1e6 },
  });
  expect(response.ok()).toBe(true);
  const body = (await response.json()) as { event: { t_s: number } };
  return Math.round(body.event.t_s * 1e6);
}

/** The sound event with the onset nearest to `onsetUs` (session time), within 20 ms. */
function eventAt(events: SoundEvent[], onsetUs: number): SoundEvent {
  const near = events
    .filter((event) => Math.abs((event.t_onset_us ?? Number.MIN_SAFE_INTEGER) - onsetUs) < 20_000)
    .sort((a, b) => Math.abs((a.t_onset_us ?? 0) - onsetUs) - Math.abs((b.t_onset_us ?? 0) - onsetUs));
  expect(near.length, `a sound event at ${onsetUs} us`).toBeGreaterThan(0);
  return near[0];
}

/** Opens the Coach view and shows the sound event log panel. */
async function openSoundLog(): Promise<Locator> {
  await page.setViewportSize({ width: 1440, height: 1000 });
  await page.goto(`${base}/coach`);
  await page.getByText('Edit layout').click();
  await page.getByRole('group', { name: 'Panels' }).getByLabel('Show Sound event log').check();
  const panel = page.locator('[data-panel="sound"]');
  await expect(panel).toBeVisible();
  // The waveforms draw only while the panel is on the screen.
  await panel.scrollIntoViewIfNeeded();
  return panel;
}

const row = (panel: Locator, id: number) => panel.locator(`tr[data-event-id="${id}"]`);

/**
 * Expects the waveform of sound event `id` in `panel`. The waveforms draw
 * only while the panel is on the screen, and the panels above the log grow
 * when the shots come (shot table, statistics). That can move the log off
 * the screen after a scroll (E2E-14 in CI on 2026-12-04: after the page
 * reload, the first `state` came after the scroll). So the check scrolls
 * to the row again on each try.
 */
async function expectWaveform(panel: Locator, id: number): Promise<void> {
  const target = row(panel, id);
  await expect(target).toBeAttached();
  await expect(async () => {
    await target.scrollIntoViewIfNeeded();
    await expect(target.getByRole('img', { name: `Waveform of sound event ${id}` })).toBeVisible({
      timeout: 1_000,
    });
  }).toPass({ timeout: 10_000 });
}

test('E2E-14 neighbour shots and handling noise are rejected with reasons shown', async ({ request }) => {
  test.setTimeout(240_000);
  const panel = await openSoundLog();
  const created = await request.post(`${base}/api/v1/session`, {
    data: { title: 'E2E-14', target_id: 'issf_10m_air_pistol', input_mode: 'camera' },
  });
  expect(created.ok(), await created.text()).toBe(true);
  const truth = await json<{ session_origin_us: number; shots: { t_us: number }[] }>(
    request,
    '/api/v1/simulator/truth',
  );
  const origin = truth.session_origin_us;
  const planned = truth.shots.map((shot) => shot.t_us).filter((tUs) => tUs > origin + 500_000);

  // G5 needs three accepted shots in the session.
  await expect
    .poll(async () => (await session(request)).shots.length, { timeout: 60_000, intervals: [250] })
    .toBeGreaterThanOrEqual(3);
  const now = await simulatorNow(request);
  const next = planned.find((tUs) => tUs > now + 1_500_000);
  expect(next, 'a later planned shot').toBeDefined();
  // 0.9 s before the shot the aim is on the target, so only G5 can reject
  // the quieter neighbour shot. 2 s after the shot the gun points away.
  const neighbourAt = await inject(request, { type: 'neighbour_shot', db: -26 }, (next ?? 0) - 900_000);
  const handlingAt = await inject(request, { type: 'handling_noise', db: -20 }, (next ?? 0) + 2_000_000);
  const last = planned.find((tUs) => tUs > handlingAt + 1_000_000);
  expect(last, 'a planned shot after the handling noise').toBeDefined();
  await expect
    .poll(() => simulatorNow(request), { timeout: 60_000, intervals: [250] })
    .toBeGreaterThan((last ?? 0) + 1_500_000);

  // Only own shots became shots: one shot per planned shot.
  const state = await session(request);
  const own = planned.filter((tUs) => tUs <= (last ?? 0)).length;
  expect(state.shots.filter((shot) => shot.t_us <= (last ?? 0) - origin + 500_000)).toHaveLength(own);
  const events = state.sound_events ?? [];
  const neighbour = eventAt(events, neighbourAt - origin);
  const handling = eventAt(events, handlingAt - origin);
  expect([neighbour.accepted, neighbour.reason]).toEqual([false, 'relative_level']);
  expect([handling.accepted, handling.reason]).toEqual([false, 'rise']);
  injected = { neighbour: neighbour.id, handling: handling.id };

  await panel.scrollIntoViewIfNeeded();
  // FR-SHOT-010: the log shows each decision with its reason, level, fire
  // kind, similarity and waveform, newest first.
  const neighbourRow = row(panel, neighbour.id);
  await expect(neighbourRow).toHaveAttribute('data-decision', 'rejected');
  await expect(neighbourRow).toHaveAttribute('data-reason', 'relative_level');
  await expect(neighbourRow).toContainText('Rejected');
  await expect(neighbourRow).toContainText('Too quiet (neighbour)');
  await expect(neighbourRow).toContainText('dBFS');
  await expectWaveform(panel, neighbour.id);
  const handlingRow = row(panel, handling.id);
  await expect(handlingRow).toHaveAttribute('data-decision', 'rejected');
  await expect(handlingRow).toHaveAttribute('data-reason', 'rise');
  await expect(handlingRow).toContainText('Not impulsive');
  await expectWaveform(panel, handling.id);
  const accepted = panel.locator('tr[data-decision="accepted"]');
  expect(await accepted.count()).toBeGreaterThanOrEqual(own);
  await expect(accepted.first()).toContainText('Accepted');
  // FR-SHOT-015: before teaching, each shot counts as live (`shot.untaught_fire_kind`).
  await expect(accepted.first()).toHaveAttribute('data-fire-kind', 'live');
  await expect(accepted.first()).toContainText('Live shot');
  const times = await panel
    .locator('tbody tr')
    .evaluateAll((rows) => rows.map((item) => Number((item as HTMLElement).dataset.tUs)));
  expect(times.length).toBeGreaterThanOrEqual(own + 2);
  expect(times).toEqual([...times].sort((a, b) => b - a));

  // After a page load the older rows have no live message. Their
  // waveforms come from the stored rows of the live session.
  await page.reload();
  const reloaded = page.locator('[data-panel="sound"]');
  for (const id of [neighbour.id, handling.id]) await expectWaveform(reloaded, id);
});

test('FR-SHOT-012 what-if shows old and new decisions and applies the values', async ({ request }) => {
  test.setTimeout(120_000);
  expect(injected, 'the E2E-14 session').not.toBeNull();
  const neighbourId = injected?.neighbour ?? -1;
  const settings = async () =>
    (
      await json<{ settings: { audio: { rel_margin_db: number; preset: string } } }>(
        request,
        '/api/v1/settings/app',
      )
    ).settings.audio;
  expect((await settings()).rel_margin_db).toBe(12);

  await page.getByText('Edit layout').click();
  await page.getByRole('group', { name: 'Panels' }).getByLabel('Show What-if').check();
  const panel = page.locator('[data-panel="whatif"]');
  await expect(panel).toBeVisible();
  await panel.scrollIntoViewIfNeeded();
  await expect(panel).toContainText('The what-if re-evaluates only the detected candidates');
  await expect(panel.getByRole('button', { name: 'Apply' })).toBeDisabled();

  // The neighbour is 14 dB below the own shots. A margin of 20 dB accepts it.
  await panel.getByLabel('Margin below my shots').fill('20');
  await panel.getByRole('button', { name: 'Run' }).click();
  const neighbourRow = panel.locator(`tr[data-event-id="${neighbourId}"]`);
  await expect(neighbourRow).toHaveAttribute('data-old', 'rejected');
  await expect(neighbourRow).toHaveAttribute('data-old-reason', 'relative_level');
  await expect(neighbourRow).toHaveAttribute('data-new', 'accepted');
  await expect(neighbourRow).toHaveAttribute('data-changed', 'true');
  await expect(neighbourRow).toContainText('Too quiet (neighbour)');
  // The handling noise stays rejected: G2 does not depend on the margin.
  const handlingRow = panel.locator(`tr[data-event-id="${injected?.handling ?? -1}"]`);
  await expect(handlingRow).toHaveAttribute('data-new', 'rejected');
  await expect(handlingRow).toHaveAttribute('data-new-reason', 'rise');
  await expect(panel.locator('tr[data-new="accepted"][data-old="accepted"]').first()).toBeVisible();
  // The what-if does not change the settings or the session.
  expect((await settings()).rel_margin_db).toBe(12);
  const logged = (await session(request)).sound_events?.find((event) => event.id === neighbourId);
  expect([logged?.accepted, logged?.reason]).toEqual([false, 'relative_level']);

  // Apply stores the values through the settings API.
  await panel.getByRole('button', { name: 'Apply' }).click();
  await expect(panel.getByRole('status')).toContainText('later decisions use the new values');
  expect(await settings()).toMatchObject({ rel_margin_db: 20, preset: 'custom' });

  // A later neighbour shot is now an accepted shot. The third injected sound
  // has a fixed waveform (FR-SIM-003): at -22 dB its peak is -26.5 dBFS, in
  // the same G5 window as the first neighbour shot (-27.1 dBFS at -26 dB).
  const truth = await json<{ session_origin_us: number; shots: { t_us: number }[] }>(
    request,
    '/api/v1/simulator/truth',
  );
  const now = await simulatorNow(request);
  const next = truth.shots.map((shot) => shot.t_us).find((tUs) => tUs > now + 1_500_000);
  expect(next, 'a later planned shot').toBeDefined();
  const laterAt = await inject(request, { type: 'neighbour_shot', db: -22 }, (next ?? 0) - 900_000);
  await expect
    .poll(() => simulatorNow(request), { timeout: 30_000, intervals: [250] })
    .toBeGreaterThan(laterAt + 1_500_000);
  const later = eventAt((await session(request)).sound_events ?? [], laterAt - truth.session_origin_us);
  expect([later.accepted, later.reason]).toEqual([true, null]);

  // Set the default margin again for the next test.
  const reset = await request.patch(`${base}/api/v1/settings/app`, {
    data: { audio: { rel_margin_db: 12 } },
  });
  expect(reset.ok()).toBe(true);
});

test('FR-COACH-006 log panel promotes a rejected event and rejects an accepted shot', async ({ request }) => {
  test.setTimeout(60_000);
  expect(injected, 'the E2E-14 session').not.toBeNull();
  const panel = page.locator('[data-panel="sound"]');
  await expect(panel).toBeVisible();

  // Promote the rejected neighbour shot: the station creates a promoted shot.
  const neighbourRow = row(panel, injected?.neighbour ?? -1);
  const before = (await session(request)).shots.filter((shot) => shot.status === 'valid').length;
  await neighbourRow.getByRole('button', { name: `Promote sound event ${injected?.neighbour}` }).click();
  await expect(neighbourRow).toContainText('Promoted');
  await expect(neighbourRow.getByRole('button')).toHaveCount(0);
  let state = await session(request);
  expect(state.shots.filter((shot) => shot.source === 'promoted')).toHaveLength(1);
  expect(state.shots.filter((shot) => shot.status === 'valid').length).toBeGreaterThanOrEqual(before + 1);
  expect(state.sound_events?.find((event) => event.id === injected?.neighbour)?.promoted).toBe(true);

  // Reject the newest accepted own shot: a soft delete with an audit entry.
  const event = (state.sound_events ?? []).filter((item) => item.accepted && item.shot_id !== null).at(-1);
  expect(event).toBeDefined();
  const acceptedRow = row(panel, event?.id ?? -1);
  await acceptedRow.getByRole('button', { name: `Reject sound event ${event?.id}` }).click();
  await expect(acceptedRow).toHaveAttribute('data-reason', 'manual_reject');
  await expect(acceptedRow).toHaveAttribute('data-decision', 'rejected');
  await expect(acceptedRow).toContainText('Rejected by user');
  state = await session(request);
  expect(state.shots.find((shot) => shot.id === event?.shot_id)?.status).toBe('deleted');
  expect(state.audit?.at(-1)).toMatchObject({ action: 'delete', shot_id: event?.shot_id });

  // Restore the shot from the same row: the event is accepted again.
  await acceptedRow.getByRole('button', { name: `Restore sound event ${event?.id}` }).click();
  await expect(acceptedRow).toHaveAttribute('data-decision', 'accepted');
  await expect(acceptedRow).toHaveAttribute('data-reason', '');
  state = await session(request);
  expect(state.shots.find((shot) => shot.id === event?.shot_id)?.status).toBe('valid');
  expect(state.audit?.at(-1)).toMatchObject({ action: 'restore', shot_id: event?.shot_id });
  expect((await request.post(`${base}/api/v1/session/action`, { data: { name: 'session.end' } })).ok()).toBe(
    true,
  );
});
