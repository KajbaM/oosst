// Wrong and extreme REST requests to each route of the station.
import { KnownIds, correctBody, fillPath, randomQuery } from '../lib/requests.mjs';
import { readRoutes } from '../lib/routes.mjs';
import { Station } from '../lib/station.mjs';
import { BROKEN_JSON, mutate } from '../lib/values.mjs';

// The random requests do not use these routes:
// - `ws` is the live stream (kind `ws`), and `preview` is a stream without an end.
// - `backup` and `restore` copy the full library, and a restore ends the station.
// - `claim` gives the station to an owner.
const LEFT_OUT = /\/(ws|preview|data\/backup|data\/restore|pairing\/claim)$|^\/$|\{\*path\}/;

export async function run(context) {
  const station = new Station(context, 'lane');
  await station.start();
  context.startClock();
  const reached = await randomRequests(context, station.client, context.random);
  const { report } = context;
  report.atLeast('requests', reached.requests, context.seconds * 5);
  report.atLeast('GET routes with a correct answer', reached.reads, reached.readRoutes * 0.5);
  report.atLeast('write routes with a correct answer', reached.writes, context.seconds >= 60 ? 20 : 1);
  if (await station.client.get('session')) return;
  report.defect('the station gives no session state at the end');
}

/**
 * Sends random requests with `client` until the end of the test. With
 * `mayUse`, each other route must refuse the client (kind `roles`).
 */
export async function randomRequests(context, client, random, mayUse = () => true) {
  const { report } = context;
  const routes = readRoutes().filter((route) => !LEFT_OUT.test(route.path));
  const ids = new KnownIds(client);
  const correct = new Set();
  let requests = 0;
  const owner = mayUse({ role: 'owner' });
  while (Date.now() < context.end()) {
    if (requests % 60 === 0) await ids.refresh();
    if (owner && requests % 90 === 0) await newSession(client, random);
    if (owner && requests % 40 === 20) await damagedFile(context, client, random, ids);
    requests += 1;

    const route = random.pick(routes);
    if (route.method === 'DELETE' && random.chance(0.7)) continue;
    const name = `${route.method} ${route.path}`;
    let path = fillPath(random, ids, route.path);
    let body;
    if (route.method === 'GET') {
      const query = randomQuery(random, ids, route.path);
      if (query) path += `?${query}`;
    } else if (random.chance(0.04)) {
      body = random.pick(BROKEN_JSON);
    } else {
      body = await correctBody(random, ids, client, route);
      for (let changes = random.pick([0, 1, 1, 1, 2, 3]); changes > 0; changes -= 1)
        body = mutate(random, body);
    }
    const sent = typeof body === 'string' ? body : (JSON.stringify(body) ?? '');
    report.action(`${route.method} ${path} ${sent}`);
    const answer = await client.check(route.method, path, sent === '' ? undefined : sent, { name });
    if (answer.status >= 200 && answer.status < 300) {
      correct.add(name);
      if (!mayUse(route))
        report.defect(`${name}: the role has no right to this route`, `status ${answer.status}`);
    }
  }
  const reads = routes.filter((route) => route.method === 'GET');
  const never = routes.map((route) => `${route.method} ${route.path}`).filter((name) => !correct.has(name));
  if (owner) report.note(`routes that gave no correct answer: ${never.join(', ') || 'none'}`);
  const readsCorrect = [...correct].filter((name) => name.startsWith('GET ')).length;
  return {
    requests,
    reads: readsCorrect,
    readRoutes: reads.length,
    writes: correct.size - readsCorrect,
  };
}

/** Ends the session and starts a new one with a shot, so that the requests have data. */
async function newSession(client, random) {
  await client.command('session.end');
  await client.check('POST', '/api/v1/session', {
    title: 'random',
    target_id: random.pick(['issf_10m_air_pistol', 'issf_10m_air_rifle']),
    input_mode: 'simulator',
  });
  await client.command('session.start');
  await client.command('sim.shot');
}

/** Exports a session, damages some bytes of the file, and imports it. */
async function damagedFile(context, client, random, ids) {
  const path = `/api/v1/history/sessions/${encodeURIComponent(ids.pick(random, 'sessions'))}/export.oosst`;
  const file = await client.check('GET', path);
  if (file.status !== 200) return;
  let bytes = Buffer.from(file.bytes);
  const changes = random.pick([0, 1, 3, 30, 300]);
  for (let change = 0; change < changes; change += 1) {
    // Half of the changes are in the header of the database file.
    bytes[random.below(random.pick([200, bytes.length]))] = random.below(256);
  }
  if (random.chance(0.2)) bytes = bytes.subarray(0, random.below(bytes.length));
  const conflict = random.pick(['copy', 'skip', 'replace', 'x']);
  context.report.action(`import of ${path} with ${changes} wrong bytes, ${bytes.length} bytes, ${conflict}`);
  await client.check('POST', `/api/v1/history/import?on_conflict=${conflict}`, bytes, {
    type: 'application/octet-stream',
  });
}
