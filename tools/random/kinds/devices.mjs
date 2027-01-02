// Faults of the camera and of the microphone at random moments of a camera
// session (FR-CAP-008, NFR-REL-003). The simulator knows each shot, so the
// test finds a missed shot, a false shot and a wrong position.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { SCENARIO, Station, pause } from '../lib/station.mjs';

const STATIONS = 3;
const TARGETS = ['issf_10m_air_pistol', 'issf_10m_air_rifle'];
/** A shot of the session belongs to a shot of the simulator up to this time difference. */
const SAME_SHOT_MS = 60;
/** The largest error of a position against the true aim at the time of the shot. */
const POSITION_MM = 1.5;
/** The first and the last time of a session, in which the test does not check a shot. */
const EDGE_MS = 1500;
/**
 * The time after a fault in which the station can miss a shot: it opens a
 * lost device again each second, and a shot needs an aim before it.
 */
const RECOVERY_MS = {
  camera_disconnect: 3000,
  microphone_disconnect: 3000,
  audio_dropout: 50,
  stall: 500,
};
/** The number of own shots after which the station refuses quieter sounds. */
const OWN_SHOTS = 3;
/**
 * The station takes one shot for each aiming run. The next run needs this
 * time outside the target (FR-TRK-002, `trace.outside_hold_ms` and a margin).
 */
const OUTSIDE_MS = 1700;
/** A loud sound near a shot can hide the shot. */
const NOISE_MS = 700;

export async function run(context) {
  const { random } = context;
  const lanes = Array.from({ length: STATIONS }, (_, index) => lane(context, index, random.fork(index)));
  await Promise.all(lanes.map((one) => one.station.start()));
  context.startClock();
  const counts = await Promise.all(lanes.map((one) => sessions(context, one)));
  const sum = (key) => counts.reduce((total, count) => total + count[key], 0);
  context.report.atLeast('checked shots', sum('checked'), context.seconds / 10);
  context.report.atLeast('faults', sum('faults'), context.seconds / 20);
}

/** One station with a shooter who fires each 4 to 8 s. */
function lane(context, index, random) {
  const basic = JSON.parse(readFileSync(SCENARIO, 'utf8'));
  const scenario = {
    ...basic,
    seed: random.below(1_000_000),
    duration_s: context.seconds + 600,
    fps: random.pick([30, 50, 60]),
    target_id: random.pick(TARGETS),
    camera: { frame_loop: 0 },
    shooter: {
      ...basic.shooter,
      hold_sigma_mm: 2,
      aim_time_s: [1.2, 3],
      // Longer than `OUTSIDE_MS`.
      off_target_s: [2, 3],
      approach_s: [0.6, 1],
      follow_through_s: 0.8,
    },
    shots: { ...basic.shots, count: Math.ceil((context.seconds + 600) / 3) },
    audio: { ...basic.audio, drift_ppm: random.pick([-80, 0, 80]) },
    events: [],
  };
  const path = join(context.data, `devices-${index}.json`);
  writeFileSync(path, JSON.stringify(scenario));
  context.report.note(`lane ${index + 1}: ${scenario.fps} fps, ${scenario.target_id}`);
  return {
    name: `lane-${index + 1}`,
    random,
    scenario,
    stalls: [],
    station: new Station(context, `lane-${index + 1}`, { scenario: path }),
  };
}

const DEVICE_FAULTS = [
  'camera_disconnect',
  'camera_disconnect',
  'microphone_disconnect',
  'audio_dropout',
  'stall',
  'stall',
];
const SOUNDS = ['neighbour_shot', 'handling_noise'];

/**
 * One random fault. Its start is the time of the request. The station knows
 * the level of the own shots after `OWN_SHOTS` shots (docs/09 §5, G5). A
 * sound of a neighbour before them can be a shot.
 */
function fault(random, ownShots) {
  const type = random.pick(ownShots >= OWN_SHOTS ? [...DEVICE_FAULTS, ...SOUNDS] : DEVICE_FAULTS);
  if (type === 'neighbour_shot') return { type, t_s: 0, db: -30 };
  if (type === 'handling_noise') return { type, t_s: 0 };
  const long = { audio_dropout: 1, stall: 1.5 }[type] ?? 4;
  return {
    type,
    t_s: 0,
    duration_s: Math.max(0.02, random.next() ** 2 * long),
  };
}

/** Gives the fault to the simulator, or stops the station for the time of a stall. */
async function inject(one, event) {
  const { client, child } = one.station;
  if (event.type !== 'stall') return client.json('POST', '/api/v1/simulator/events', event);
  const now = (await client.get('simulator'))?.now_us;
  // Windows has no signal to stop a program.
  if (now === undefined || process.platform === 'win32' || !child?.kill('SIGSTOP')) return false;
  await pause(event.duration_s * 1000);
  child.kill('SIGCONT');
  const end = (await client.get('simulator'))?.now_us ?? now;
  one.stalls.push({ ...event, t_s: now / 1e6, duration_s: (end - now) / 1e6 });
  return true;
}

async function sessions(context, one) {
  const count = { checked: 0, faults: 0 };
  const { client } = one.station;
  const { random, scenario } = one;
  while (Date.now() < context.end()) {
    const length = Math.min(20_000 + random.below(25_000), context.end() - Date.now());
    if (length < 8_000) break;
    const created = await client.json('POST', '/api/v1/session', {
      title: 'devices',
      target_id: scenario.target_id,
      input_mode: 'camera',
    });
    if (!created) return count;
    const end = Date.now() + length;
    while (Date.now() < end - 6_000) {
      await pause(500 + random.below(7_000));
      const shots = (await client.get('session'))?.shots.length ?? 0;
      const event = fault(random, shots);
      context.report.action(`${one.name}: ${JSON.stringify(event)}`);
      if (await inject(one, event)) count.faults += 1;
    }
    await pause(Math.max(0, end - Date.now()));
    count.checked += await endAndCheck(context, one);
  }
  return count;
}

/** Ends the session and compares its shots with the simulator. Returns the number of checked shots. */
async function endAndCheck(context, one) {
  const { client } = one.station;
  const { report } = context;
  const live = await client.get('session');
  const origin = (await client.get('simulator'))?.session_origin_us;
  await client.command('session.end');
  const ended = await client.get('session');
  if (!live || origin == null || !ended) return 0;
  const length = Math.floor(live.elapsed_us / 1000);
  const from = Math.floor(origin / 1000);
  const truth = await client.get(`simulator/truth?from_ms=${from}&to_ms=${from + length}&step_ms=1`);
  if (!truth) return 0;
  const ms = (t_us) => (t_us - origin) / 1000;
  const fired = truth.shots.map((shot) => ms(shot.t_us));
  const shots = ended.shots.map((shot) => ({ ...shot, ms: shot.t_us / 1000 }));
  const near = (time, others) => others.some((other) => Math.abs(time - other) <= SAME_SHOT_MS);
  const faults = [...truth.events, ...one.stalls]
    .map((event) => ({ ...event, start: event.t_s * 1000 - origin / 1000 }))
    .filter((event) => event.start > -10_000 && event.start < length);
  const inside = (time) => time > EDGE_MS && time < length - EDGE_MS;
  const stalls = faults.filter((event) => event.type === 'stall');
  const expected = fired.filter(
    (time, index) =>
      inside(time) &&
      !faults.some((event) => hides(event, time)) &&
      (!(fired[index - 1] > 0) || seenOutside(truth, stalls, fired[index - 1], time) >= OUTSIDE_MS),
  );
  const sounds = (time) =>
    JSON.stringify((ended.sound_events ?? []).filter((sound) => Math.abs(sound.t_us / 1000 - time) < 1500));
  const text = () =>
    `faults ${JSON.stringify(faults.map(({ type, start, duration_s }) => [type, Math.round(start), duration_s]))}, shots ${JSON.stringify(shots.map((shot) => Math.round(shot.ms)))}, fired ${JSON.stringify(fired.filter((time) => time > 0 && time < length).map(Math.round))}`;
  for (const time of expected)
    if (
      !near(
        time,
        shots.map((shot) => shot.ms),
      )
    )
      report.defect(
        `${one.name}: a shot is missing`,
        `at ${Math.round(time)} ms, sounds near it ${sounds(time)}, ${text()}`,
      );
  for (const shot of shots) {
    if (!near(shot.ms, fired)) {
      report.defect(`${one.name}: a shot that nobody fired`, `at ${Math.round(shot.ms)} ms, ${text()}`);
      continue;
    }
    const index = Math.round((shot.t_us + origin - truth.path.from_us) / truth.path.step_us);
    const [x, y] = [truth.path.x_mm[index], truth.path.y_mm[index]];
    if (shot.x_mm == null || x === undefined) continue;
    const error = Math.hypot(shot.x_mm - x, shot.y_mm - y);
    report.count('positions');
    if (error > POSITION_MM)
      report.defect(
        `${one.name}: a wrong position`,
        `${error.toFixed(2)} mm at ${Math.round(shot.ms)} ms, ${text()}`,
      );
  }
  report.count('expected shots', expected.length);
  report.count('shots', shots.length);
  return expected.length;
}

/** True when the station can miss a shot at `time` because of the fault. */
function hides(event, time) {
  const recovery = RECOVERY_MS[event.type];
  if (recovery === undefined) return Math.abs(time - event.start) < NOISE_MS;
  return time > event.start - 50 && time < event.start + event.duration_s * 1000 + recovery;
}

/** The time in ms in which a station without a stall sees the aim outside the target, between two shots. */
function seenOutside(truth, stalls, from, to) {
  let seen = 0;
  for (let ms = Math.round(from); ms < to; ms += 1) {
    const stopped = stalls.some(({ start, duration_s }) => ms >= start && ms < start + duration_s * 1000);
    if (truth.path.phase[ms] === 'off_target' && !stopped) seen += 1;
  }
  return seen;
}
