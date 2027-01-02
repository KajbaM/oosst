// Random allowed settings during a camera session (FR-SET-001, FR-SET-003).
// Each answer must show the values that it stored, a new start must keep
// them, and after a reset the station must find each shot again.
import { readFileSync, writeFileSync } from 'node:fs';
import { isDeepStrictEqual } from 'node:util';
import { join } from 'node:path';
import { SCENARIO, Station, pause } from '../lib/station.mjs';
import { endSession, inside, newAim, sameShot } from '../lib/truth.mjs';

const STATIONS = 3;
const TARGETS = ['issf_10m_air_pistol', 'issf_10m_air_rifle'];
/** The largest error of a position against the true aim at the time of the shot. */
const POSITION_MM = 1.5;
/** After the reset, the camera can start again, and a shot needs a new aiming run. */
const RECOVERY_MS = 6000;
/** Settings that open the network, or that another program or folder depends on. */
const NOT_CHANGED = [
  'audio.device_id',
  'camera.device_id',
  'network.lan_enabled',
  'network.mdns',
  'station.data_dir',
  'station.port',
  'station.portable',
];

export async function run(context) {
  const { random } = context;
  const lanes = Array.from({ length: STATIONS }, (_, index) => lane(context, index, random.fork(index)));
  await Promise.all(lanes.map((one) => one.station.start()));
  context.startClock();
  await Promise.all(lanes.map((one) => rounds(context, one)));
  const { report } = context;
  const sum = (key) => lanes.reduce((total, one) => total + one.count[key], 0);
  report.note(`settings that changed: ${new Set(lanes.flatMap((one) => [...one.changed])).size}`);
  report.atLeast('stored changes', sum('stored'), context.seconds / 2);
  report.atLeast('checked shots', sum('shots'), context.seconds / 20);
}

/** One station with a shooter who fires each 4 to 8 s. */
function lane(context, index, random) {
  const basic = JSON.parse(readFileSync(SCENARIO, 'utf8'));
  const scenario = {
    ...basic,
    seed: random.below(1_000_000),
    duration_s: context.seconds + 600,
    fps: random.pick([50, 60]),
    target_id: random.pick(TARGETS),
    camera: { frame_loop: 0 },
    shooter: {
      ...basic.shooter,
      hold_sigma_mm: 2,
      aim_time_s: [1.2, 3],
      // Long enough for a new aiming run (`newAim`).
      off_target_s: [2, 3],
      approach_s: [0.6, 1],
      follow_through_s: 0.8,
    },
    shots: { ...basic.shots, count: Math.ceil((context.seconds + 600) / 3) },
    events: [],
  };
  const path = join(context.data, `settings-${index}.json`);
  writeFileSync(path, JSON.stringify(scenario));
  return {
    name: `lane-${index + 1}`,
    random,
    scenario,
    changed: new Set(),
    count: { stored: 0, shots: 0 },
    station: new Station(context, `lane-${index + 1}`, { scenario: path }),
  };
}

async function rounds(context, one) {
  const { station, random } = one;
  const schema = await station.client.get('settings/schema');
  one.defaults = await station.client.get('settings/app');
  if (!schema || !one.defaults) return;
  one.leaves = leaves(schema).filter(({ key }) => !NOT_CHANGED.includes(key));
  while (Date.now() < context.end()) {
    await startSession(one);
    const changes = Date.now() + 4_000 + random.below(6_000);
    while (Date.now() < changes) {
      await change(context, one);
      await pause(random.below(800));
    }
    if (random.chance(0.3)) {
      await startAgain(context, one);
      await startSession(one);
    }
    await reset(context, one);
    // The session keeps the preview that `session.preview_mode` gave it at its start.
    await station.client.command('session.preview', { on: false });
    const from = (await station.client.get('session'))?.elapsed_us / 1000 + RECOVERY_MS;
    await pause(18_000);
    await checkShots(context, one, from);
  }
}

async function startSession({ station, scenario }) {
  await station.client.command('session.end');
  await station.client.json('POST', '/api/v1/session', {
    title: 'settings',
    target_id: scenario.target_id,
    input_mode: 'camera',
  });
}

/** Changes some settings at once. The station stores all of them or none. */
async function change(context, one) {
  const { random, station, leaves: all } = one;
  const before = await station.client.get('settings/app');
  const picked = Array.from({ length: random.pick([1, 1, 2, 4]) }, () => random.pick(all));
  const values = new Map(picked.map(({ key, value }) => [key, value(random)]));
  const patch = nested(values);
  context.report.action(`${one.name}: ${JSON.stringify(patch)}`);
  const answer = await station.client.check('PATCH', '/api/v1/settings/app', patch, {
    name: 'PATCH settings',
  });
  const after = await station.client.get('settings/app');
  if (!before || !after) return;
  const stored = answer.status === 200;
  context.report.count(stored ? 'stored changes' : 'refused changes');
  const expected = new Map(flat(before.settings));
  if (stored) for (const [key, value] of values) expected.set(key, value);
  const wrong = differences(expected, after.settings, stored ? linked(values) : []);
  if (wrong.length > 0)
    context.report.defect(
      `${stored ? 'a stored' : 'a refused'} change gives another value of ${wrong[0].key}`,
      `${JSON.stringify(wrong.slice(0, 5))} after ${JSON.stringify(patch)}`,
    );
  if (!stored) return;
  one.count.stored += 1;
  for (const key of values.keys()) one.changed.add(key);
}

/** Stops or kills the station. The new start has the same settings. */
async function startAgain(context, one) {
  const { random, station } = one;
  const before = await station.client.get('settings/app');
  const killed = random.chance(0.5);
  context.report.action(`${one.name}: ${killed ? 'kill' : 'stop'} and start`);
  await (killed ? station.kill() : station.stop());
  await station.start();
  const after = await station.client.get('settings/app');
  if (!before || !after) return;
  context.report.count('new starts');
  if (after.load_error) context.report.defect('the settings have a load error', after.load_error);
  const wrong = differences(new Map(flat(before.settings)), after.settings);
  if (wrong.length > 0)
    context.report.defect(
      `a new start changes the setting ${wrong[0].key}`,
      JSON.stringify(wrong.slice(0, 5)),
    );
}

/** Resets each changed setting. The result must be the settings of a new station. */
async function reset(context, one) {
  const { client } = one.station;
  const changed = Object.keys((await client.get('settings/app'))?.sources ?? {});
  const patch = nested(new Map(changed.map((key) => [key, null])));
  context.report.action(`${one.name}: reset of ${changed.length} settings`);
  await client.check('PATCH', '/api/v1/settings/app', patch, { name: 'reset of the settings' });
  const after = await client.get('settings/app');
  if (!after) return;
  const wrong = differences(new Map(flat(one.defaults.settings)), after.settings);
  if (wrong.length > 0)
    context.report.defect(
      `a reset does not give the default of ${wrong[0].key}`,
      JSON.stringify(wrong.slice(0, 5)),
    );
}

/** After the reset, the station must find each shot, and no other one. */
async function checkShots(context, one, from) {
  const { report } = context;
  const session = await endSession(one.station);
  if (!session) return;
  const { length, truth, fired, shots } = session;
  const text = `reset at ${Math.round(from - RECOVERY_MS)} ms, shots ${JSON.stringify(shots.map((shot) => Math.round(shot.ms)))}, fired ${JSON.stringify(fired.filter((time) => time > 0 && time < length).map(Math.round))}`;
  const expected = fired.filter(
    (time, index) => time > from && inside(time, length) && newAim(truth, fired[index - 1], time),
  );
  for (const time of expected)
    if (
      !sameShot(
        time,
        shots.map((shot) => shot.ms),
      )
    ) {
      const near = session.sounds.filter((sound) => Math.abs(sound.t_us / 1000 - time) < 1500);
      report.defect(
        'a shot after the reset is missing',
        `${one.name} at ${Math.round(time)} ms, sounds near it ${JSON.stringify(near)}, ${text}`,
      );
    }
  for (const shot of shots.filter(({ ms }) => ms > from)) {
    if (!sameShot(shot.ms, fired))
      report.defect(
        'a shot after the reset that nobody fired',
        `${one.name} at ${Math.round(shot.ms)} ms, ${text}`,
      );
    else if (shot.error_mm > POSITION_MM)
      report.defect(
        'a wrong position after the reset',
        `${one.name} ${shot.error_mm.toFixed(2)} mm at ${Math.round(shot.ms)} ms, ${text}`,
      );
  }
  one.count.shots += expected.length;
  report.count('checked shots', expected.length);
}

/** The settings of the schema: the key, and a function that gives a random allowed value. */
function leaves(schema) {
  const found = [];
  const resolve = (node) => {
    let one = node;
    while (one.$ref) one = { ...schema.$defs[one.$ref.split('/').at(-1)], ...one, $ref: undefined };
    return one;
  };
  const walk = (node, path) => {
    const one = resolve(node);
    if (one.properties)
      for (const [name, child] of Object.entries(one.properties)) walk(child, [...path, name]);
    else {
      const value = generator(one, resolve);
      if (value) found.push({ key: path.join('.'), value });
    }
  };
  walk(schema, []);
  return found;
}

/** A function that gives a random allowed value, or `null` for a kind that the test does not change. */
function generator(node, resolve) {
  const one = resolve(node);
  if ('const' in one) return () => one.const;
  if (one.enum) return (random) => random.pick(one.enum);
  const choices = one.oneOf ?? one.anyOf;
  if (choices) {
    const all = choices.map((choice) => generator(choice, resolve)).filter(Boolean);
    return all.length > 0 ? (random) => random.pick(all)(random) : null;
  }
  const types = [one.type].flat();
  if (types.includes('boolean')) return (random) => random.chance(0.5);
  if (types.includes('integer') || types.includes('number')) return number(one, types);
  if (types.includes('array') && one.items) {
    const item = generator(one.items, resolve);
    if (!item) return null;
    return (random) => {
      const most = Math.min(one.maxItems ?? 4, 6);
      const least = one.minItems ?? 0;
      const list = Array.from({ length: least + random.below(most - least + 1) }, () => item(random));
      // A list of names has each name one time.
      return typeof list[0] === 'string' ? [...new Set(list)] : list;
    };
  }
  if (types.includes('null') && types.length === 1) return () => null;
  if (one.pattern === '^#[0-9a-fA-F]{6}$')
    return (random) => `#${random.below(0x1000000).toString(16).padStart(6, '0')}`;
  if (types.includes('string') && one.maxLength)
    return (random) => random.pick(['a', 'Šošić ♥', 'x'.repeat(one.maxLength)]);
  return null;
}

/** The limits, the default, and values between the limits. */
function number(one, types) {
  const { minimum = one.exclusiveMinimum === 0 ? 0.001 : -100, maximum = 100 } = one;
  const between = types.includes('integer')
    ? (random) => minimum + random.below(maximum - minimum + 1)
    : (random) => minimum + random.next() * (maximum - minimum);
  const list = [() => minimum, () => maximum, between, between, between];
  if (types.includes('null')) list.push(() => null);
  return (random) => random.pick(list)(random);
}

/** The document of a list of dotted keys. */
function nested(values) {
  const document = {};
  for (const [key, value] of values) {
    const path = key.split('.');
    const name = path.pop();
    let node = document;
    for (const part of path) node = node[part] ??= {};
    node[name] = value;
  }
  return document;
}

/** The dotted keys and the values of a document. */
function flat(document, path = []) {
  return Object.entries(document).flatMap(([name, value]) =>
    value !== null && typeof value === 'object' && !Array.isArray(value) && Object.keys(value).length > 0
      ? flat(value, [...path, name])
      : [[[...path, name].join('.'), value]],
  );
}

/** Settings that the station changes together with the settings of the patch. */
function linked(values) {
  const keys = [];
  // A preset of the sound detection writes its values, and a value of its own makes it `custom`.
  if ([...values.keys()].some((key) => key.startsWith('audio.') || key.startsWith('shot.')))
    keys.push('audio.preset');
  return keys;
}

/** True for equal values. A file can round a number, and a list of names has no order. */
function same(a, b) {
  if (typeof a === 'number' && typeof b === 'number')
    return Math.abs(a - b) <= 1e-6 * Math.max(1, Math.abs(a));
  if (!Array.isArray(a) || !Array.isArray(b)) return isDeepStrictEqual(a, b);
  const ordered = (list) => (typeof list[0] === 'string' ? list.toSorted() : list);
  const [first, second] = [ordered(a), ordered(b)];
  return first.length === second.length && first.every((value, index) => same(value, second[index]));
}

/** The settings of a document that do not have the expected value. */
function differences(expected, document, ignored = []) {
  const actual = new Map(flat(document));
  return [...new Set([...expected.keys(), ...actual.keys()])]
    .filter((key) => !ignored.includes(key) && !same(expected.get(key), actual.get(key)))
    .map((key) => ({ key, expected: expected.get(key), actual: actual.get(key) }));
}
