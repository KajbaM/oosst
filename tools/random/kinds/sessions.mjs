// Random correct commands on the shots of live and of stored sessions, and
// SIGKILL of the station. After each step the totals must agree with the
// shots, and the library with the live state. A crash must not change a
// session, because the station answers after the library has the change
// (FR-SES-006, FR-CAL-011, FR-DATA-007, NFR-REL-001).
import { changes } from '../lib/changes.mjs';
import { parse } from '../lib/client.mjs';
import { Station, pause, slowScenario } from '../lib/station.mjs';
import { checkSame, checkTotals, checkViews } from '../lib/totals.mjs';

/** The part of the steps with a SIGKILL. */
const KILLS = 0.002;
/** The most changes of a recovered session after a SIGKILL. */
const LATE_CHANGES = 6;
const TARGETS = ['issf_10m_air_pistol', 'issf_10m_air_rifle'];
/** The targets of the plan with a change of the target. */
const TWO_TARGETS = ['issf_25m_precision_pistol', 'issf_25m_rapid_fire_pistol'];
const SCOPES = ['from_shot', 'series', 'session'];
const KINDS = ['match', 'sighter', 'practice', 'calibration'];
const ACTIVE = ['created', 'running', 'paused'];
/** The fields of a session that a crash must not change. */
const KEPT = ['title', 'notes', 'target_id', 'zero', 'corrections', 'annotations', 'preset_id'];

export async function run(context) {
  const { random, report } = context;
  const scenario = slowScenario(context.data);
  const lanes = ['free', 'presets', 'targets'].map((plan, index) => ({
    plan,
    station: new Station(context, plan, { scenario }),
    random: random.fork(index),
  }));
  await Promise.all(lanes.map(prepare));
  context.startClock();
  await Promise.all(lanes.map((lane) => steps(context, lane)));
  const count = (key) => report.counts.get(key) ?? 0;
  report.atLeast('shots', count('shots'), context.seconds / 4);
  report.atLeast('changes of stored sessions', count('stored changes'), context.seconds / 5);
  report.atLeast('kills', count('kills'), context.seconds / 100);
  report.atLeast('checked views', count('checked views'), context.seconds / 10);
}

/** Starts the station, and gives the lane the presets of its plan. */
async function prepare(lane) {
  const { client } = await lane.station.start().then(() => lane.station);
  if (lane.plan === 'presets') lane.presets = await client.get('presets');
  if (lane.plan !== 'targets') return;
  const [first, second] = TWO_TARGETS;
  const made = await client.json('POST', '/api/v1/presets/import', {
    id: 'two',
    schema: 'oosst.preset.v1',
    name: 'Two targets',
    discipline: '*',
    scoring_totals: 'decimal',
    start: 'auto',
    pause_stops_timer: true,
    auto_end: true,
    phases: [freePhase('first'), freePhase('second', second), freePhase('third', first)],
  });
  if (!made) throw new Error('the station does not take the preset with two targets');
  lane.presets = [{ id: made.id, target_id: first }];
}

const freePhase = (label, target) => ({
  kind: 'free',
  label,
  shot_kind: 'practice',
  duration_s: null,
  max_shots: null,
  series_size: 5,
  accept_shots: true,
  windows: null,
  end_when: ['manual'],
  out_of_window_policy: 'flag',
  signals: [],
  ...(target ? { target_id: target } : {}),
});

async function steps(context, lane) {
  const { station, random } = lane;
  const { report } = context;
  const { client } = station;
  lane.act = (name, args = {}) => {
    report.action(`${lane.plan}: ${name} ${JSON.stringify(args)}`);
    return station.client.command(name, args);
  };
  lane.post = (path, body) => {
    report.action(`${lane.plan}: ${path} ${JSON.stringify(body)}`);
    return station.client.check('POST', `/api/v1/${path}`, body);
  };
  await newSession(lane);
  while (Date.now() < context.end()) {
    if (random.chance(KILLS)) await crash(context, lane);
    const session = await client.get('session');
    if (!session) return;
    checkTotals(report, session, 'the live session');
    await step(context, lane, session);
    await checkLibrary(context, lane);
  }
}

async function newSession(lane) {
  const { random } = lane;
  const preset = lane.presets && random.pick(lane.presets);
  await lane.post('session', {
    title: `r${random.below(1e6)}`,
    target_id: preset?.target_id ?? random.pick(TARGETS),
    input_mode: 'simulator',
    ...(preset ? { preset: preset.id } : {}),
  });
  await lane.act('session.start');
}

/** One step of a user. */
async function step({ report }, lane, session) {
  const { random, act } = lane;
  const active = ACTIVE.includes(session.status);
  if (session.status === 'paused' && random.chance(0.4)) {
    await act('session.resume');
    return;
  }
  if (active && random.chance(0.5)) {
    if ((await act('sim.shot')).status === 200) report.count('shots');
    else await pause(100);
    return;
  }
  if (active && lane.presets && random.chance(0.3)) {
    await act(random.pick(['session.phase.next', 'timer.skip', 'target.confirm']));
    return;
  }
  if (session.status === 'idle' || session.status === 'recovered') await newSession(lane);
  else if (random.chance(0.6)) await changeLive(report, lane, session);
  else if (active && session.shots.length > 8 && random.chance(0.2)) await act('session.end');
  else if (session.status === 'ended') {
    if (random.chance(0.1)) await act('session.discard', { confirm: true });
    else if (random.chance(0.1)) await newSession(lane);
    else await changeStored(report, lane, session);
  } else if (session.status === 'discarded') {
    if (random.chance(0.4)) await act('session.discard.undo');
    else if (random.chance(0.2)) await newSession(lane);
  }
}

/** One change of the session that the station shows. */
async function changeLive(report, lane, session) {
  const { random, act, post } = lane;
  const ids = session.shots.map((shot) => shot.id);
  const shot = { shot_id: ids.length > 0 ? random.pick(ids) : 0 };
  const place = { x_mm: random.millimetres(30), y_mm: random.millimetres(30) };
  const sounds = session.sound_events ?? [];
  const nudge = { kind: 'nudge', direction: random.pick(['up', 'down', 'left', 'right']), step_mm: 0.5 };
  const set = { kind: 'set', x_mm: random.millimetres(3), y_mm: random.millimetres(3) };
  await random.pick([
    () => act('shot.delete', shot),
    () => act('shot.restore', shot),
    () => act('shot.exclude', shot),
    () => act('shot.include', shot),
    () => act('shot.undo'),
    () => act('shot.set_kind', { ...shot, kind: random.pick(KINDS) }),
    () => act('session.sighter', { on: random.chance(0.5) }),
    () => act('session.pause'),
    () => act('session.resume'),
    () => correct(report, lane, session, { ...place, scope: random.pick(SCOPES) }),
    () => correct(report, lane, session, { ...place, scope: random.pick(SCOPES) }),
    () =>
      post('session/zero', {
        change: random.pick([nudge, set]),
        scope: random.pick(['from_now', 'series', 'session']),
      }),
    () => act('calib.mpi_zero', { last_n: 3, scope: random.pick(['from_now', 'series']) }),
    () => sounds.length > 0 && act('shot.promote', { sound_event_id: random.pick(sounds).id }),
  ])();
}

/** A correction from the last shot. It must never use a shot on a former target. */
async function correct(report, lane, session, body) {
  const last = session.shots.filter((shot) => shot.status === 'valid').at(-1);
  const answer = await lane.post('session/correct-shot', body);
  if (answer.status === 200 && last && last.target_id !== session.target_id)
    report.defect('a correction uses a shot on a former target', JSON.stringify(last).slice(0, 300));
}

/** One change of the ended session in the library. The live state must follow. */
async function changeStored(report, lane, session) {
  const { random, post, station } = lane;
  const id = session.session_id;
  const numbers = session.shots.map((shot) => shot.number);
  const shot = { shot_number: numbers.length > 0 ? random.pick(numbers) : 1 };
  const place = { x_mm: random.millimetres(30), y_mm: random.millimetres(30) };
  const roll = { roll_deg: random.millimetres(5) };
  const [name, body] = random.pick([
    ['correct-shot', { ...shot, ...place, scope: random.pick(SCOPES) }],
    ['exclude-shot', { ...shot, excluded: random.chance(0.6) }],
    ['set-kind', { ...shot, kind: random.pick(KINDS) }],
    ['recompute', {}],
    ['recalibrate', { ...shot, scope: random.pick(SCOPES), change: roll }],
    ['shot-delay', { delay_us: random.below(20_000) }],
  ]);
  const answer = await post(`sessions/${id}/${name}`, body);
  const stored = (await station.client.get(`history/sessions/${id}`))?.snapshot;
  if (!stored) return;
  checkTotals(report, stored, 'the stored session');
  if (answer.status === 200) report.count('stored changes');
  if (answer.status >= 400) checkSame(report, session, stored, `a refused ${name}`);
  else if (name === 'recompute') checkSame(report, session, stored, 'recompute');
  const live = await station.client.get('session');
  if (live?.session_id === id) checkSame(report, live, stored, `the live state after ${name}`);
}

/** The library must have the state that the station shows. */
async function checkLibrary({ report }, { random, station }) {
  const { client } = station;
  const session = await client.get('session');
  if (!session?.session_id || !['paused', 'ended'].includes(session.status)) return;
  const id = session.session_id;
  const answer = await client.send('GET', `/api/v1/history/sessions/${id}`);
  if (answer.status === 200) checkSame(report, session, JSON.parse(answer.bytes).snapshot, 'the library');
  else if (session.status === 'ended')
    report.defect('the library does not have the ended session', `status ${answer.status}`);
  if (session.status === 'ended' && random.chance(0.3)) await checkViews(report, client, id, session);
}

/**
 * SIGKILL at the same time as the answer of a command. The library must have
 * all that the answer shows, so the test reads nothing between the answer
 * and the SIGKILL.
 */
async function crash({ report }, lane) {
  const { station, random, act } = lane;
  const former = await station.client.get('session');
  const ids = (former?.shots ?? []).map((shot) => shot.id);
  const shot = { shot_id: ids.length > 0 ? random.pick(ids) : 0 };
  const [name, args] = random.pick([
    ['sim.shot'],
    ['shot.exclude', shot],
    ['shot.delete', shot],
    ['shot.set_kind', { ...shot, kind: random.pick(KINDS) }],
  ]);
  const answer = await act(name, args);
  await station.kill();
  const before = answer.status === 200 ? parse(answer.bytes) : former;
  report.action(`${lane.plan}: SIGKILL, ${before?.status}, ${before?.shots.length} shots`);
  if (answer.status === 200) report.count('kills after a change');
  await station.start();
  report.count('kills');
  if (!before?.session_id || ['idle', 'discarded'].includes(before.status)) return;
  const stored = (await station.client.get(`history/sessions/${before.session_id}`))?.snapshot;
  if (!stored) {
    report.defect('a crash removes the session', `${before.status}, ${before.shots.length} shots`);
    return;
  }
  const status = before.status === 'ended' ? 'ended' : 'recovered';
  if (stored.status !== status)
    report.defect('wrong status after a crash', `${before.status} gives ${stored.status}, not ${status}`);
  checkTotals(report, stored, 'the session after a crash');
  checkSame(report, before, stored, 'a crash');
  for (const field of KEPT) {
    const other = changes({ [field]: before[field] ?? null }, { [field]: stored[field] ?? null });
    if (other.length > 0) report.defect(`a crash changes ${field}`, other.join('; ').slice(0, 800));
  }
  await checkViews(report, station.client, before.session_id, stored);
  for (let left = lane.random.below(LATE_CHANGES); left > 0; left -= 1) {
    const now = await station.client.get(`history/sessions/${before.session_id}`);
    await changeStored(report, lane, now.snapshot);
  }
}
