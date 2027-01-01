// What can a viewer and a coach change? The test pairs one client of each
// role over a LAN address and sends random requests and messages with its
// token. A viewer must change nothing. A coach must not change what only
// the owner can change (docs/17 §2, FR-NET-003).
import { changes } from '../lib/changes.mjs';
import { Station, pause } from '../lib/station.mjs';
import { randomRequests } from './rest.mjs';
import { randomMessages } from './ws.mjs';

/** The routes of docs/17 §4.10 that each role can use. */
const RIGHTS = { viewer: ['public', 'read'], coach: ['public', 'read', 'coach'] };
/** The settings that only the owner can change. */
const OWNER_SETTINGS = ['network', 'station', 'storage'];
const SHARED_STATE = [
  'settings/trace',
  'targets',
  'presets',
  'shooters',
  'equipment',
  'calibration-profiles',
  'comparisons',
  'history/sessions',
];

export async function run(context) {
  const { report } = context;
  if (!context.lanAddress) throw new Error('this computer has no LAN address');
  const station = new Station(context, 'lane', { settings: { network: { lan_enabled: true, mdns: false } } });
  await station.start();
  const owner = station.client;
  const lan = `http://${context.lanAddress}:${station.port}`;
  const stranger = await owner.withToken(lan).send('GET', '/api/v1/settings/app');
  if (stranger.status !== 401)
    report.defect('a client without a token reads the settings', `status ${stranger.status}`);

  const clients = {};
  for (const role of ['viewer', 'coach']) clients[role] = await pair(owner, lan, role);
  await recordSessions(owner);

  const end = Date.now() + context.seconds * 1000;
  const half = Date.now() + context.seconds * 500;
  // The viewer first: the shared state then stays the same.
  await check({ ...context, end: () => half }, owner, clients.viewer, 'viewer', sharedState);
  // Without an active session, a coach can start one. So the station must
  // look at the settings that the new session brings.
  await owner.command('session.end');
  await check({ ...context, end: () => end }, owner, clients.coach, 'coach', ownerState);
  for (const [role, client] of Object.entries(clients)) await revoke(context, owner, client, role);
}

async function pair(owner, lan, role) {
  const pairing = await owner.json('POST', '/api/v1/pairing/start', { role });
  // The station accepts one PIN each second.
  await pause(1200);
  const client = owner.withToken(lan);
  const body = { pin: pairing?.pin, client_id: `random-${role}`, client_name: role };
  const paired = await client.json('POST', '/api/v1/pairing/complete', body);
  if (!paired?.client_token) throw new Error(`the ${role} is not paired`);
  return owner.withToken(lan, paired.client_token);
}

/** A stored session with a shot, and a paused session. Only a command can change them. */
async function recordSessions(owner) {
  for (const last of ['session.end', 'session.pause']) {
    await owner.json('POST', '/api/v1/session', {
      title: 'owner',
      target_id: 'issf_10m_air_pistol',
      input_mode: 'simulator',
    });
    for (const name of ['session.start', 'sim.shot']) await owner.command(name);
    for (let tries = 0; tries < 100 && !(await owner.get('session')).shots.length; tries += 1)
      await pause(200);
    await pause(2000);
    await owner.command(last);
  }
}

/** What only the owner can change. */
async function ownerState(owner) {
  const { settings } = await owner.get('settings/app');
  const { clients } = { clients: [], ...(await owner.get('pairing/clients')) };
  return {
    settings: OWNER_SETTINGS.map((group) => [group, settings[group]]),
    clients: clients.map((client) => `${client.client_id} ${client.role}`).sort(),
  };
}

async function sharedState(owner) {
  const state = { ...(await ownerState(owner)), allSettings: (await owner.get('settings/app')).settings };
  for (const path of SHARED_STATE) state[path] = await owner.get(path);
  const session = await owner.get('session');
  // The station stores a paused session again each few seconds, also
  // without a request.
  const active = state['history/sessions'].find((stored) => stored.id === session.session_id);
  if (session.status === 'paused') delete active?.updated_utc;
  state.session = [session.session_id, session.title, session.status, session.target_id, session.shots];
  return state;
}

/** Runs `tries` of one role and compares the state before and after. */
async function check(context, owner, client, role, readState) {
  const { report } = context;
  const before = await readState(owner);
  const compare = async (what) => {
    const after = await readState(owner);
    for (const key of Object.keys(before)) {
      const found = changes(before[key], after[key]);
      if (found.length > 0)
        report.defect(`a ${role} changed ${key} with ${what}`, found.slice(0, 10).join('\n  '));
    }
  };
  await directTries(context, owner, client, role);
  await compare('the direct tries');
  const mayUse = (route) => RIGHTS[role].includes(route.role);
  const random = context.random;
  const [requests, messages] = await Promise.all([
    randomRequests(context, client, random.fork(1), mayUse),
    randomMessages(context, client, random.fork(2)),
  ]);
  await pause(1000);
  await compare('random requests and messages');
  report.atLeast(`requests of the ${role}`, requests.requests, context.seconds);
  report.atLeast(`messages of the ${role}`, messages.messages, context.seconds * 5);
  if (role === 'viewer') {
    for (const name of messages.accepted.keys()) report.defect(`a viewer ran the command ${name}`);
  } else report.atLeast('commands of the coach', messages.accepted.size, 3);
}

/** Tries to get more rights, also with the cookie and with the headers of a proxy. */
async function directTries({ report }, owner, client, role) {
  const taken = { lan_enabled: false, mdns: true };
  const document = await owner.get('settings/export');
  const settings = { ...document.settings, network: taken, station: { lane_name: 'taken' } };
  const action = (name, args = {}) => ['POST', 'session/action', { name, args }];
  const session = (overrides) => [
    'POST',
    'session',
    { title: 'taken', target_id: 'issf_10m_air_pistol', input_mode: 'simulator', overrides },
  ];
  const tries = [
    ['PATCH', 'settings/app', { network: taken }],
    ['PATCH', 'settings/app', { 'network.mdns': true }],
    ['PATCH', 'settings/app', { Network: taken }],
    ['PATCH', 'settings/app', { '': { network: taken } }],
    ['PATCH', 'settings/app', { metrics: { control_time_ms: 900 }, station: { lane_name: 'taken' } }],
    ['PATCH', 'settings/app', { storage: null, network: null }],
    ['POST', 'settings/import', { ...document, settings }],
    session({ network: { mdns: true } }),
    session({ station: { lane_name: 'taken' } }),
    action('session.discard', { confirm: true }),
    action('sim.shot'),
    action(' sim.shot'),
    action('SIM.shot'),
    action('calib.wizard.start'),
    ['POST', 'pairing/start', { role: 'owner' }],
    ['POST', 'pairing/start', { role: 'coach' }],
    ['POST', 'pairing/claim', { client_id: `random-${role}`, client_name: 'taken' }],
    ['DELETE', 'pairing/clients/random-viewer'],
    ['GET', 'pairing/clients'],
    ['GET', 'data'],
    ['GET', '/data'],
    ['GET', 'data/'],
    ['GET', '%64ata'],
    ['GET', 'x/../data'],
    ['POST', 'data/delete-sessions', { confirm: 'DELETE' }],
  ];
  const token = client.headers.authorization.replace('Bearer ', '');
  const { port } = new URL(client.base);
  const ways = {
    token: {},
    cookie: { authorization: '', cookie: `oosst_token_${port}=${token}; oosst_token=${token}` },
    proxy: { 'x-forwarded-for': '127.0.0.1', 'x-real-ip': '127.0.0.1', forwarded: 'for=127.0.0.1' },
    method: { 'x-http-method-override': 'GET' },
  };
  for (const [method, path, body] of tries) {
    for (const [way, headers] of Object.entries(ways)) {
      const name = `${method} ${path} ${body ? JSON.stringify(body).slice(0, 120) : ''}`;
      report.action(`${role} with ${way}: ${name}`);
      const { status } = await client.check(method, `/api/v1/${path}`, body, { headers });
      if (status < 400) report.defect(`a ${role} can do ${name}`, `with ${way}: status ${status}`);
    }
  }
}

/** The owner removes a client: its stream closes and its token is not valid. */
async function revoke(context, owner, client, role) {
  const { report } = context;
  const stream = new WebSocket(`${client.base.replace('http', 'ws')}/api/v1/ws`, { headers: client.headers });
  const closed = new Promise((done) => (stream.onclose = () => done(true)));
  await new Promise((done) => {
    stream.onmessage = done;
    stream.onopen = () => {
      const data = { protocol: 'oosst.v1', client_id: `random-${role}`, client_name: role, want: ['*'] };
      stream.send(JSON.stringify({ type: 'hello', data }));
    };
    setTimeout(done, context.limitMs);
  });
  await owner.check('DELETE', `/api/v1/pairing/clients/random-${role}`);
  const inTime = await Promise.race([closed, pause(context.limitMs).then(() => false)]);
  if (!inTime) report.defect(`the stream of the removed ${role} stays open`);
  const { status } = await client.send('GET', '/api/v1/settings/app');
  if (status !== 401) report.defect(`the removed ${role} still reads the settings`, `status ${status}`);
}
