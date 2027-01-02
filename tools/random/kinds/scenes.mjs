// Camera sessions in random scenes: target, size in the picture, light,
// noise, blur, camera mode, shooter, recoil and sound (docs/design/08,
// docs/design/09). The simulator knows each shot, so the test finds a missed
// shot, a false shot and a wrong position.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { ROOT, SCENARIO, Station, pause } from '../lib/station.mjs';
import { endSession, inside, sameShot } from '../lib/truth.mjs';

const LANES = 3;
const SESSION_MS = 35_000;
/** The time that a station needs to start, and that a short session needs at least. */
const SHORTEST_MS = 25_000;
const TARGETS = [
  'issf_10m_air_pistol',
  'issf_10m_air_rifle',
  'issf_25m_precision_pistol',
  'issf_25m_rapid_fire_pistol',
  'issf_50m_rifle',
];
const RESOLUTIONS = [
  [640, 480],
  [800, 600],
  [1280, 720],
];
/** The smallest and the largest radius of the black in the picture. */
const RADIUS_PX = [20, 150];

export async function run(context) {
  context.startClock();
  const counts = await Promise.all(
    Array.from({ length: LANES }, (_, index) => lane(context, index, context.random.fork(index))),
  );
  const checked = counts.reduce((total, count) => total + count, 0);
  context.report.atLeast('checked shots', checked, context.seconds / 10);
}

/** One new station after the other, each with its own scene. Returns the number of checked shots. */
async function lane(context, index, random) {
  let checked = 0;
  for (let number = 1; context.end() - Date.now() > SHORTEST_MS; number += 1) {
    const name = `lane-${index + 1}-${number}`;
    const scene = randomScene(random);
    context.report.action(`${name}: ${describe(scene)}`);
    const path = join(context.data, `${name}.json`);
    writeFileSync(path, JSON.stringify(scene.scenario));
    const station = new Station(context, name, {
      scenario: path,
      // Without the correction, the recoil moves the position (docs/design/09 §7).
      settings: { trace: { recoil_correction: scene.scenario.shots.recoil } },
    });
    await station.start();
    checked += await session(context, station, scene, name);
    await station.stop();
  }
  return checked;
}

const between = (random, low, high) => Math.round((low + random.next() * (high - low)) * 1000) / 1000;

function randomScene(random) {
  const basic = JSON.parse(readFileSync(SCENARIO, 'utf8'));
  const target_id = random.pick(TARGETS);
  const target = JSON.parse(readFileSync(join(ROOT, `data/targets/${target_id}.json`), 'utf8'));
  const radius_mm = target.black.diameter_mm / 2;
  const resolution = random.pick(RESOLUTIONS);
  const radius_px = between(random, RADIUS_PX[0], Math.min(RADIUS_PX[1], resolution[1] / 4));
  const black = between(random, 10, 60);
  /** The spread of the hold as a part of the radius. */
  const hold = between(random, 0.02, 0.2);
  const recoil = random.chance(0.5);
  // Three large pictures at 100 fps are too much for a computer of the
  // Nightly. The correction of the recoil needs more than 30 fps when the
  // hold is large (docs/design/09 §7).
  const rates = [30, 50, 60, 100].filter(
    (fps) => (fps < 100 || resolution[1] <= 600) && (fps >= 50 || !recoil),
  );
  const scenario = {
    ...basic,
    seed: random.below(1_000_000),
    duration_s: 600,
    fps: random.pick(rates),
    format: random.pick(['MJPEG', 'GREY', 'YUYV', 'NV12']),
    resolution,
    target_id,
    px_per_mm: radius_px / radius_mm,
    lighting: {
      black,
      paper: Math.min(235, black + between(random, 60, 190)),
      gradient: between(random, -40, 40),
      noise_sigma: between(random, 0, 8),
      blur_sigma: between(random, 0.5, 2.5),
      flicker_hz: random.pick([0, 0, 100]),
      flicker_amplitude: 0.1,
    },
    exposure_us: 1500,
    shooter: {
      ...basic.shooter,
      hold_sigma_mm: radius_mm * hold,
      tremor_mm: radius_mm * 0.005,
      pulse_mm: radius_mm * 0.01,
      breath_mm: radius_mm * 0.1,
      flinch_mm: radius_mm * 0.03,
      aim_time_s: [1.2, 4],
      // Longer than `trace.outside_hold_ms`.
      off_target_s: [2, 3],
      approach_s: [0.6, 1],
      follow_through_s: 0.8,
    },
    shots: { count: 100, fire_mode: random.pick(['dry', 'air', 'cartridge']), recoil },
    audio: {
      rate: random.pick([44100, 48000]),
      click_db: between(random, -20, -4),
      noise_db: between(random, -75, -55),
      av_offset_ms: 0,
      drift_ppm: between(random, -100, 100),
    },
    events: [],
  };
  return { scenario, radius_mm, radius_px, hold };
}

function describe({ scenario, radius_px, hold }) {
  const { target_id, fps, format, resolution, lighting, shots, audio } = scenario;
  return JSON.stringify({ target_id, radius_px, hold, fps, format, resolution, lighting, shots, audio });
}

/** The largest error of one position and of the median position, as parts of the radius of the black. */
function limits({ scenario, radius_px, hold }) {
  const usual = 1 / radius_px + 0.03;
  // The correction leaves a movement below 6 x the usual one of the aim
  // (docs/design/09 §7). This movement grows with the hold and with the time
  // between two frames.
  const recoil = scenario.shots.recoil ? (50 * hold) / scenario.fps : 0;
  return { each: usual + recoil, median: usual + recoil / 4 };
}

async function session(context, station, scene, name) {
  const { report } = context;
  const { scenario, radius_mm } = scene;
  const created = await station.client.json('POST', '/api/v1/session', {
    title: name,
    target_id: scenario.target_id,
    input_mode: 'camera',
  });
  if (!created) return 0;
  await pause(Math.max(0, Math.min(SESSION_MS, context.end() - Date.now())));
  const ended = await endSession(station);
  if (!ended) return 0;
  const { fired, shots, length, sounds } = ended;

  const expected = fired.filter((time) => inside(time, length));
  for (const time of expected) {
    const times = shots.map((shot) => shot.ms);
    if (sameShot(time, times)) continue;
    const heard = sounds.filter((sound) => Math.abs(sound.t_us / 1000 - time) < 300);
    report.defect(
      `${name}: a shot is missing`,
      `at ${Math.round(time)} ms, sounds near it ${JSON.stringify(heard)}, ${describe(scene)}`,
    );
  }
  const own = shots.filter((shot) => sameShot(shot.ms, fired));
  for (const shot of shots.filter((one) => !own.includes(one)))
    report.defect(`${name}: a shot that nobody fired`, `at ${Math.round(shot.ms)} ms, ${describe(scene)}`);

  for (const shot of own.filter((one) => one.error_mm == null))
    report.defect(`${name}: a shot without a position`, `at ${Math.round(shot.ms)} ms, ${describe(scene)}`);
  const errors = own.flatMap((shot) => (shot.error_mm == null ? [] : [shot.error_mm / radius_mm]));
  errors.sort((a, b) => a - b);
  const limit = limits(scene);
  const median = errors[Math.floor((errors.length - 1) / 2)] ?? 0;
  const text = `errors ${errors.map((error) => (error * 100).toFixed(1))} % of the radius`;
  report.note(`${name}: ${own.length} shots, ${text}`);
  if (median > limit.median || errors.at(-1) > limit.each)
    report.defect(`${name}: a wrong position`, `${text}, ${describe(scene)}`);
  report.count('expected shots', expected.length);
  report.count('positions', errors.length);
  return expected.length;
}
