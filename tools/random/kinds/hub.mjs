// A range hub with 3 paired lanes: random sessions, later changes and
// deletions on the lanes, and SIGKILL of the lanes and of the hub. At the
// end, the hub must have the sessions of the lanes (FR-HUB-007).
import { Station, pause, slowScenario } from '../lib/station.mjs';

const LANES = 3;
/** The part of the steps with a SIGKILL of one station. */
const KILLS = 0.01;
/** The changes of each lane after the hub has its sessions. */
const LATE_CHANGES = 8;
/** The time that the hub has for the last changes. It reads each lane each 60 s. */
const SYNC_LIMIT_MS = 150_000;
const SHOT_FIELDS = [
  'number',
  'x_mm',
  'y_mm',
  'score_int',
  'score_tenths',
  'counted_tenths',
  'status',
  'kind',
];
const ACTIVE = ['created', 'running', 'paused'];

export async function run(context) {
  const { random, report } = context;
  const { hub, lanes } = await startRange(context, { paired: LANES });
  context.startClock();
  while (Date.now() < context.end()) {
    if (random.chance(KILLS)) await killOne(context, random.pick([hub, ...lanes]));
    await randomStep(context, random.pick(lanes));
  }
  for (const { client } of lanes) {
    const session = await client.get('session');
    if (!ACTIVE.includes(session?.status)) continue;
    if (session.status === 'created') await client.command('session.start');
    await client.command('session.end');
  }
  const sessions = await synchronized(report, hub, lanes);
  report.atLeast('sessions on the lanes', sessions, LANES);
  // The hub has each session now, so these changes must replace its copies.
  for (const lane of lanes) {
    const act = () => null;
    for (let times = 0; times < LATE_CHANGES; times += 1)
      await changeStored(context, lane, { session_id: null }, act);
  }
  await synchronized(report, hub, lanes);
}

/** Waits until the hub has the sessions of the lanes. Returns their number. */
async function synchronized(report, hub, lanes) {
  const start = Date.now();
  let left = await differences(hub, lanes);
  while (left.length > 0 && Date.now() - start < SYNC_LIMIT_MS) {
    await pause(2000);
    left = await differences(hub, lanes);
  }
  for (const { what, details } of left) report.defect(`the hub and a lane are different: ${what}`, details);
  const lists = await Promise.all(lanes.map((lane) => lane.client.get('history/sessions')));
  const sessions = lists.flat().length;
  if (left.length === 0)
    report.note(
      `${sessions} sessions on the lanes, equal on the hub after ${Math.round((Date.now() - start) / 1000)} s`,
    );
  return sessions;
}

/** Starts a hub and 3 lanes, and pairs the first `paired` lanes with the hub. */
export async function startRange(context, { paired }) {
  const scenario = slowScenario(context.data);
  const hub = new Station(context, 'hub', { hub: true });
  const lanes = Array.from(
    { length: LANES },
    (_, index) => new Station(context, `lane-${index + 1}`, { scenario }),
  );
  for (const station of [hub, ...lanes]) await station.start();
  for (const [index, lane] of lanes.entries()) {
    const url = `http://127.0.0.1:${lane.port}/`;
    const added = await hub.client.json('POST', '/api/v1/hub/stations', { url });
    if (!added) throw new Error(`the hub does not add the lane ${lane.name}`);
    if (index >= paired) continue;
    const pairing = await lane.client.json('POST', '/api/v1/pairing/start', { role: 'coach' });
    const route = `/api/v1/hub/stations/${added.station_id}/pair`;
    if (!(await hub.client.json('POST', route, { pin: pairing?.pin })))
      throw new Error(`the hub does not pair with the lane ${lane.name}`);
  }
  return { hub, lanes };
}

async function killOne(context, station) {
  context.report.action(`SIGKILL of ${station.name}`);
  context.report.count(`kills of ${station.name}`);
  await station.kill();
  if (context.random.chance(0.5)) await pause(context.random.next() * 3000);
  await station.start();
}

/** One step of a user at one lane. */
async function randomStep({ random, report }, lane) {
  const { client } = lane;
  const act = (name, args = {}) => {
    report.action(`${lane.name}: ${name} ${JSON.stringify(args)}`);
    return client.command(name, args);
  };
  const session = await client.get('session');
  const active = ACTIVE.includes(session.status);
  if (active && random.chance(0.6)) {
    if (session.status === 'created') await act('session.start');
    else if (session.shots.length > 2 && random.chance(0.6)) await act('session.end');
    else if (session.status === 'paused') await act('session.resume');
    else if ((await act('sim.shot')).status !== 200) await pause(50);
    return;
  }
  if (!active && (session.status === 'idle' || random.chance(0.15))) {
    const title = `r${random.below(1e6)}`;
    report.action(`${lane.name}: new session ${title}`);
    await client.check('POST', '/api/v1/session', {
      title,
      target_id: 'issf_10m_air_pistol',
      input_mode: 'simulator',
    });
    return;
  }
  await changeStored({ random, report }, lane, session, act);
  await pause(random.next() * 200);
}

/** Changes or deletes one session of the library of a lane. */
async function changeStored({ random, report }, lane, session, act) {
  const { client } = lane;
  const list = (await client.get('history/sessions')) ?? [];
  if (list.length === 0) return;
  const { id } = random.pick(list);
  const stored = await client.get(`history/sessions/${id}`);
  const shots = stored?.snapshot.shots ?? [];
  if (shots.length === 0) return;
  const shot = { shot_number: random.pick(shots).number };
  const change = (name, body) => {
    report.action(`${lane.name}: ${name} of ${id} ${JSON.stringify(body)}`);
    return client.check('POST', `/api/v1/sessions/${id}/${name}`, body);
  };
  const choice = random.next();
  if (choice < 0.3) {
    await change('correct-shot', {
      ...shot,
      x_mm: random.millimetres(30),
      y_mm: random.millimetres(30),
      scope: random.pick(['from_shot', 'series', 'session']),
    });
  } else if (choice < 0.45) await change('exclude-shot', { ...shot, excluded: random.chance(0.6) });
  else if (choice < 0.6)
    await change('set-kind', { ...shot, kind: random.pick(['match', 'sighter', 'practice']) });
  else if (choice < 0.65) await change('recompute', {});
  else if (choice < 0.7) await change('shot-delay', { delay_us: random.below(20_000) });
  else if (choice < 0.9) {
    if (id === session.session_id)
      await act('session.update', { title: `u${random.below(1e6)}`, notes: `n${random.below(1e6)}` });
  } else if (choice < 0.93) {
    report.action(`${lane.name}: delete ${id}`);
    await client.check('DELETE', `/api/v1/history/sessions/${id}`);
  }
}

/** The part of a stored session that the hub and the lane must share. */
async function content(station, id) {
  const answer = await station.client.send('GET', `/api/v1/history/sessions/${id}`);
  if (answer.status !== 200) return { missing: `status ${answer.status}` };
  const { snapshot } = JSON.parse(answer.bytes);
  const totals = Object.entries(snapshot.summary?.by_kind ?? {}).filter(([, total]) => total.shots > 0);
  return {
    title: snapshot.title,
    notes: snapshot.notes,
    shots: snapshot.shots.map((shot) => SHOT_FIELDS.map((field) => shot[field])),
    totals: Object.fromEntries(totals),
  };
}

/** Each difference between a finished session of a lane and the same session of the hub. */
async function differences(hub, lanes) {
  const found = [];
  for (const lane of lanes) {
    for (const session of (await lane.client.get('history/sessions')) ?? []) {
      if (!['ended', 'recovered'].includes(session.status ?? 'ended')) continue;
      const [own, other] = [await content(lane, session.id), await content(hub, session.id)];
      const fields = other.missing
        ? ['missing session']
        : Object.keys(own).filter((field) => !same(own[field], other[field]));
      if (fields.length === 0) continue;
      const pair = fields.map(
        (field) =>
          `${field}: ${JSON.stringify(own[field])} on the lane, ${JSON.stringify(other[field])} on the hub`,
      );
      found.push({
        what: fields.join(', '),
        details: `${lane.name} ${session.id}: ${pair.join('; ').slice(0, 1500)}`,
      });
    }
  }
  return found;
}

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
