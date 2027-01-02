// The calibration wizard on a new station with a random camera mount:
// rotation, mirror, roll, scale and video delay (docs/design/10 §6). One
// script of the simulator moves the gun through all steps, and then fires
// control shots. Their positions show that the complete calibration is correct.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { ROOT, SCENARIO, Station, pause } from '../lib/station.mjs';
import { endSession, sameShot } from '../lib/truth.mjs';

const LANES = 3;
const WIZARD = '/api/v1/calibration/wizard';
const TARGETS = ['issf_10m_air_pistol', 'issf_10m_air_rifle', 'issf_25m_precision_pistol', 'issf_50m_rifle'];
const RESOLUTIONS = [
  [640, 480],
  [800, 600],
  [1280, 720],
];
const TAPS = 8;
const ZERO_SHOTS = 3;
const CONTROL_SHOTS = 5;
const FPS = 100;
const FRAME_MS = 1000 / FPS;
/** The time from the start of a station to the end of its control shots, and a margin. */
const ROUND_MS = 105_000;

export async function run(context) {
  context.startClock();
  const counts = await Promise.all(
    Array.from({ length: LANES }, (_, index) => lane(context, index, context.random.fork(index))),
  );
  const checked = counts.reduce((total, count) => total + count, 0);
  context.report.atLeast('checked shots', checked, CONTROL_SHOTS);
}

async function lane(context, index, random) {
  let checked = 0;
  for (let number = 1; number === 1 || context.end() - Date.now() > ROUND_MS; number += 1) {
    const name = `lane-${index + 1}-${number}`;
    const mount = randomMount(random);
    context.report.action(`${name}: ${describe(mount)}`);
    const path = join(context.data, `${name}.json`);
    writeFileSync(path, JSON.stringify(mount.scenario));
    const station = new Station(context, name, {
      scenario: path,
      settings: { calibration: { mpi_shots: ZERO_SHOTS } },
    });
    await station.start();
    checked += await calibrate(context, station, mount, name);
    await station.stop();
  }
  return checked;
}

const between = (random, low, high) => Math.round((low + random.next() * (high - low)) * 1000) / 1000;

function randomMount(random) {
  const basic = JSON.parse(readFileSync(SCENARIO, 'utf8'));
  const target_id = random.pick(TARGETS);
  const target = JSON.parse(readFileSync(join(ROOT, `data/targets/${target_id}.json`), 'utf8'));
  const radius_mm = target.black.diameter_mm / 2;
  const resolution = random.pick(RESOLUTIONS);
  const radius_px = between(random, 25, resolution[1] / 7);
  const { script, times, gun } = gunScript(random, radius_mm);
  const scenario = {
    ...basic,
    seed: random.below(1_000_000),
    duration_s: Math.ceil(times.end) + 60,
    fps: FPS,
    format: random.pick(['MJPEG', 'GREY', 'YUYV', 'NV12']),
    resolution,
    target_id,
    px_per_mm: radius_px / radius_mm,
    orientation: {
      rotate: random.pick([0, 90, 180, 270]),
      mirror_h: random.chance(0.3),
      mirror_v: random.chance(0.3),
    },
    camera: { calibrated: false, roll_deg: between(random, -12, 12) },
    exposure_us: 1500,
    shots: { count: script.shots.length, fire_mode: random.pick(['dry', 'air']) },
    audio: {
      rate: random.pick([44100, 48000]),
      click_db: between(random, -14, -6),
      noise_db: between(random, -70, -58),
      av_offset_ms: between(random, -20, 40),
      drift_ppm: between(random, -60, 60),
    },
    script,
    events: [],
  };
  return { scenario, radius_mm, radius_px, times, gun };
}

/**
 * The path of the aim on the time of the session. `times` has the start of
 * each part in s, and `gun` the error of the gun: the group of the zero
 * shots is there while the user aims at the centre.
 */
function gunScript(random, radius_mm) {
  const path = [];
  const shots = [];
  let now = 0;
  const go = (seconds, x, y) =>
    path.push({ t_s: round((now += seconds)), x_mm: round(x * radius_mm), y_mm: round(y * radius_mm) });
  const hold = (seconds) => go(seconds, path.at(-1).x_mm / radius_mm, path.at(-1).y_mm / radius_mm);
  const times = {};

  path.push({ t_s: 0, x_mm: 0, y_mm: 0 });
  hold(7); // Device check.
  times.orientation = now;
  go(0.8, 1.3, 0);
  hold(1);
  go(0.8, 1.3, 1.3);
  hold(2);
  go(1, 0, 0);
  hold(1);
  times.scale_lock = now;
  hold(5);
  times.roll = now;
  for (let sweep = 0; sweep < 6; sweep += 1) go(1, sweep % 2 ? -1 : 1, 0);
  hold(4);
  go(0.5, 0, -1);
  for (let sweep = 0; sweep < 8; sweep += 1) go(1, 0, sweep % 2 ? -1 : 1);
  go(0.5, 0, 0);
  hold(2);
  times.tap_test = now;
  for (let tap = 0; tap < TAPS; tap += 1) {
    hold(1 + random.next() * 0.5);
    shots.push({ t_s: round(now), jolt_mm: [0, round(radius_mm * 0.1)] });
  }
  hold(2);
  times.zeroing = now;
  /** Outside the target, and in the range of a script (1000 mm). */
  const outside = -Math.min(12, 950 / radius_mm);
  const gun = [between(random, -0.2, 0.2), between(random, -0.2, 0.2)];
  const shot = (x, y) => {
    // The aim leaves the target before each shot, so the trace ends.
    go(0.4, 0, outside);
    hold(2);
    go(0.5, x, y);
    hold(1);
    shots.push({ t_s: round(now) });
    hold(0.6);
  };
  const spread = () => between(random, -0.05, 0.05);
  for (let number = 0; number < ZERO_SHOTS; number += 1) shot(gun[0] + spread(), gun[1] + spread());
  hold(1);
  times.control = now;
  for (let number = 0; number < CONTROL_SHOTS; number += 1)
    shot(gun[0] + between(random, -0.9, 0.9), gun[1] + between(random, -0.9, 0.9));
  hold(1.5);
  times.end = now;
  return { script: { path, shots }, times, gun: gun.map((value) => value * radius_mm) };
}

const round = (value) => Math.round(value * 1000) / 1000;

function describe({ scenario, radius_px }) {
  const { target_id, format, resolution, orientation, camera, audio } = scenario;
  return JSON.stringify({
    target_id,
    radius_px,
    format,
    resolution,
    orientation,
    roll_deg: camera.roll_deg,
    audio,
  });
}

/** Does all steps of the wizard and the control shots. Returns the number of checked shots. */
async function calibrate(context, station, mount, name) {
  const { client } = station;
  const { report } = context;
  const { scenario, times, radius_mm, radius_px } = mount;
  const defect = (what, text) => {
    report.defect(`${name}: ${what}`, `${text}, ${describe(mount)}`);
    return 0;
  };
  const started = await client.json('POST', WIZARD, { target_id: scenario.target_id });
  if (!started?.wizard) return 0;

  /** The time of the script in s. */
  const clock = async () => {
    const simulator = await client.get('simulator');
    return (simulator.now_us - simulator.session_origin_us) / 1e6;
  };
  const until = async (time) => pause(Math.max(0, (time - (await clock())) * 1000));
  /** Waits for a result of the step and accepts it. */
  const step = async (which, before, result) => {
    for (;;) {
      const { wizard } = await client.get('calibration/wizard');
      if (wizard?.current !== which)
        return defect(`the wizard is not at the step ${which}`, JSON.stringify(wizard));
      if (result(wizard)) {
        report.note(`${name}: ${which} ${JSON.stringify(result(wizard))}`);
        return (await client.json('POST', `${WIZARD}/accept`)) ?? 0;
      }
      if ((await clock()) > before)
        return defect(`no good result of the step ${which}`, JSON.stringify(wizard));
      await pause(200);
    }
  };

  const check = ({ device_check }) => device_check?.passed && { rate: device_check.rate };
  if (!(await step('device_check', times.orientation, check))) return 0;
  if (!(await step('orientation', times.scale_lock, ({ orientation }) => orientation?.proposal))) return 0;
  if (!(await step('image_quality', times.scale_lock, () => true))) return 0;
  await until(times.scale_lock);
  await client.json('POST', `${WIZARD}/retry`);
  const scale = ({ scale_lock }) => scale_lock?.stable && { s_locked: scale_lock.s_locked };
  if (!(await step('scale_lock', times.roll, scale))) return 0;
  const roll = ({ roll: one }) => one?.vertical_ok && { roll_deg: one.roll_deg, axis: one.vertical_axis_deg };
  if (!(await step('roll', times.tap_test, roll))) return 0;
  // A tap after the accept is a shot of the zeroing step.
  await until(times.zeroing - 1.5);
  const { wizard } = await client.get('calibration/wizard');
  const { result, taps } = wizard.tap_test;
  if (!result || taps.some((tap) => tap.problem))
    return defect('a tap without a shake of the image', JSON.stringify(wizard.tap_test));
  const late = result.av_offset_us / 1000 - scenario.audio.av_offset_ms;
  if (Math.abs(late) > FRAME_MS) return defect('a wrong video delay', `${late} ms`);
  // The times of single taps differ by up to a frame period, so the step can
  // refuse the result (docs/design/21 Q-CAL-3). Then the delay stays 0.
  report.count(result.accepted ? 'tap tests' : 'refused tap tests');
  await client.json('POST', `${WIZARD}/${result.accepted ? 'accept' : 'skip'}`);
  const zero = ({ zeroing }) => zeroing?.result && { delta_mm: zeroing.result.delta_mm };
  if (!(await step('zeroing', times.control, zero))) return 0;
  await client.json('POST', `${WIZARD}/skip`);
  await client.command('session.phase.next');

  await until(times.end);
  const ended = await endSession(station);
  if (!ended) return 0;
  const control = scenario.script.shots.slice(TAPS + ZERO_SHOTS);
  const fired = control.map((shot) => shot.t_s * 1000);
  const shots = ended.shots.filter((shot) => sameShot(shot.ms, fired));
  const [gx, gy] = groupCentre(scenario.script, mount);
  const errors = shots.map((shot) => {
    const index = Math.round(
      (shot.t_us + ended.origin - ended.truth.path.from_us) / ended.truth.path.step_us,
    );
    const { x_mm, y_mm } = ended.truth.path;
    return Math.hypot(shot.x_mm - (x_mm[index] - gx), shot.y_mm - (y_mm[index] - gy)) / radius_mm;
  });
  const text = `errors ${errors.map((error) => (error * 100).toFixed(1))} % of the radius`;
  report.note(`${name}: ${shots.length}/${control.length} control shots, ${text}, ${describe(mount)}`);
  if (shots.length !== control.length)
    return defect('a control shot is missing', `${shots.map((shot) => shot.ms)} of ${fired}`);
  if (Math.max(...errors) > 0.01 + 0.3 / radius_px)
    return defect('a wrong position after the calibration', text);
  return shots.length;
}

/** The centre of the zero shots: the wizard moves it to the centre of the target. */
function groupCentre({ path, shots }) {
  const aim = shots
    .slice(TAPS, TAPS + ZERO_SHOTS)
    .map((shot) => path.find((point) => point.t_s === shot.t_s));
  return ['x_mm', 'y_mm'].map((axis) => aim.reduce((sum, point) => sum + point[axis], 0) / aim.length);
}
