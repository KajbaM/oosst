// Wrong and extreme messages on the live stream of the station (docs/17 §3).
import { Station, pause } from '../lib/station.mjs';
import { BROKEN_JSON, WRONG_VALUES, mutate } from '../lib/values.mjs';

const TARGETS = ['issf_10m_air_pistol', 'issf_10m_air_rifle'];
const CHANNELS = [
  'state',
  'aim',
  'shot',
  'sound',
  'timer',
  'perf',
  'notes',
  'preview',
  'audio.level',
  'episode',
  'x',
];
const SOCKETS = 6;
/**
 * A client sends no more messages while this number of commands waits. The
 * station answers a command after the disk has its change (NFR-REL-001). So a
 * faster client only makes its own queue longer, and a slow disk would then
 * make each answer late.
 */
const MAX_WAITING = 10;
/** The codes of a command that the station could not do, without a fault of the message. */
const DEFECT_CODES = ['internal', 'internal_error', 'storage_error', 'unavailable', 'timeout'];
/** The only problem that the station may tell: a write takes more than 3 s (docs/17 §3.3). */
const SLOW_DISK = /^The disk of the station is slow/;

export async function run(context) {
  const station = new Station(context, 'lane');
  await station.start();
  context.startClock();
  const reached = await randomMessages(context, station.client, context.random);
  const { report } = context;
  report.atLeast('messages', reached.messages, context.seconds * 20);
  for (const name of ['session.new', 'session.start', 'sim.shot'])
    report.atLeast(`correct ${name}`, reached.accepted.get(name) ?? 0, 1);
}

/** What the test learned from the messages of the station: the ids for the next commands. */
class Known {
  epoch = 'x';
  session = 'x';
  shots = ['x'];
  notes = ['x'];
  sounds = [1];

  learn(message) {
    const { type, data } = message;
    if (type === 'welcome') this.epoch = data.epoch;
    if (type === 'state' && data) {
      this.session = data.session_id ?? this.session;
      this.shots = (data.shots ?? []).map((shot) => shot.id).concat('x');
      this.sounds = (data.sound_events ?? []).map((sound) => sound.id).concat(1);
    }
    if (type === 'ack' && data?.result?.id) this.notes.push(data.result.id);
  }
}

/** The correct arguments of each command (docs/17 §3.7). */
function commands(random, known, presets) {
  const mm = () => random.pick([1, 2, 0.5, -3, 0, 1000]);
  const shot = () => ({ shot_id: random.pick(known.shots) });
  return {
    'session.new': () => ({
      title: 'random',
      target_id: random.pick(TARGETS),
      input_mode: random.pick(['simulator', 'camera']),
      preset: random.pick(presets),
      overrides: {},
      tags: ['a'],
    }),
    'session.start': () => ({}),
    'session.cancel': () => ({}),
    'session.pause': () => ({}),
    'session.resume': () => ({}),
    'session.preview': () => ({ on: random.chance(0.3) }),
    'session.end': () => ({}),
    'session.discard': () => ({ confirm: true }),
    'session.discard.undo': () => ({}),
    'session.sighter': () => ({ on: random.chance(0.5) }),
    'session.phase.next': () => ({}),
    'session.update': () => ({ title: 'other', notes: 'n', tags: ['b'], conditions: { wind: 'x' } }),
    'shot.undo': () => ({}),
    'shot.delete': shot,
    'shot.restore': shot,
    'shot.exclude': shot,
    'shot.include': shot,
    'shot.promote': () => ({ sound_event_id: random.pick(known.sounds) }),
    'shot.place': () => ({ ...shot(), x_mm: mm(), y_mm: mm() }),
    'shot.set_kind': () => ({ ...shot(), kind: random.pick(['sighter', 'practice', 'match']) }),
    'calib.nudge': () => ({ dx_mm: mm(), dy_mm: mm() }),
    'calib.set_zero': () => ({ x_mm: mm(), y_mm: mm() }),
    'calib.last_shot': () => ({
      x_mm: mm(),
      y_mm: mm(),
      scope: random.pick(['from_now', 'series', 'session', 'from_shot']),
    }),
    'calib.mpi_zero': () => ({ last_n: 3, scope: 'session' }),
    'calib.set_av_offset': () => ({
      av_offset_us: random.pick([0, 5000, -20_000]),
      commit: random.chance(0.5),
    }),
    'camera.set_control': () => ({ key: 'exposure', value: 3 }),
    'detector.set': () => ({ min_confidence: 0.5 }),
    'audio.set': () => ({ rel_margin_db: 12 }),
    'annotation.add': () => ({ text: 'note', t_us: 1000 }),
    'annotation.edit': () => ({ id: random.pick(known.notes), text: 'other' }),
    'annotation.delete': () => ({ id: random.pick(known.notes) }),
    'timer.skip': () => ({}),
    'timer.extend': () => ({ seconds: 30 }),
    'target.confirm': () => ({}),
    'sim.shot': () => ({}),
    'sim.aim': () => ({ x_mm: mm(), y_mm: mm() }),
    'no.such.command': () => ({}),
  };
}

/** A correct message of a client. */
function message(random, known, args, id) {
  const choice = random.next();
  if (choice < 0.6) {
    const often = ['session.new', 'session.start', 'sim.shot', 'sim.shot', 'session.resume'];
    const name = random.pick([...Object.keys(args), ...often]);
    return { type: 'cmd', id, data: { name, args: args[name]() } };
  }
  const other = [
    {
      type: 'subscribe',
      id,
      data: { ch: random.pick(CHANNELS), from_seq: random.pick([0, 1, 100, 1e9]), spike_delay: true },
    },
    { type: 'unsubscribe', id, data: { ch: random.pick(CHANNELS) } },
    { type: 'ping', data: { t0: random.pick([0, 1e15, ...WRONG_VALUES]) } },
    {
      type: 'client.perf',
      data: { e2e_p50_ms: 5, e2e_p95_ms: 9, render_fps: 60, dropped_render_frames: 0 },
    },
    { type: 'snapshot.get', id },
    { type: random.pick(['preview.debug', 'hello', 'time', 'x']), data: { mode: 'x' } },
  ];
  return random.pick([other[0], ...other]);
}

/** One client of the live stream. */
class Socket {
  constructor(context, client, known, name) {
    this.context = context;
    this.known = known;
    this.name = name;
    /** Commands without a change that wait for their answer: id to `{name, sent}`. */
    this.waiting = new Map();
    this.accepted = new Map();
    /** The frames that arrived, and the time of the last one. */
    this.frames = 0;
    this.lastFrame = performance.now();
    const url = `${client.base.replace('http', 'ws')}/api/v1/ws`;
    this.socket = new WebSocket(url, { headers: client.headers });
    this.socket.binaryType = 'arraybuffer';
    this.socket.onmessage = (event) => this.receive(event.data);
    this.opened = new Promise((done) => {
      this.socket.onopen = () => done(true);
      this.socket.onerror = () => done(false);
    });
  }

  get isOpen() {
    return this.socket.readyState === WebSocket.OPEN;
  }

  /** No command waits for an answer, or none can come. */
  get isDone() {
    return !this.isOpen || this.waiting.size === 0;
  }

  receive(data) {
    const { report } = this.context;
    this.frames += 1;
    this.lastFrame = performance.now();
    if (typeof data !== 'string') return report.count('binary frames');
    let received;
    try {
      received = JSON.parse(data);
    } catch {
      return report.defect('a text frame of the station is not JSON', data.slice(0, 300));
    }
    this.known.learn(received);
    const { type, id, ch } = received;
    if (type === 'error' && ch) this.checkProblem(received.data?.message, data);
    else if (type === 'error') this.checkError(received.data?.code, 'error message', data);
    if (type !== 'ack') return undefined;
    const waiting = this.waiting.get(id);
    this.waiting.delete(id);
    if (waiting) this.checkTime(waiting);
    if (received.data?.ok) {
      report.count('ack ok');
      if (waiting) this.accepted.set(waiting.name, (this.accepted.get(waiting.name) ?? 0) + 1);
    } else
      this.checkError(received.data?.error?.code, `refusal of ${waiting?.name ?? 'a changed message'}`, data);
    return undefined;
  }

  /** A problem of the session or of the station has a message and no code. */
  checkProblem(message, text) {
    const { report } = this.context;
    if (SLOW_DISK.test(message)) report.count('slow disk');
    else report.defect('the station tells a problem', text.slice(0, 300));
  }

  checkError(code, what, text) {
    const { report } = this.context;
    if (!code) report.defect(`${what} without a code`, text.slice(0, 300));
    else if (DEFECT_CODES.includes(code)) report.defect(`${what} with the code ${code}`, text.slice(0, 300));
    else report.count(code);
  }

  checkTime({ name, sent }) {
    const ms = performance.now() - sent;
    if (ms > this.context.limitMs)
      this.context.report.defect(`late answer to ${name} on the live stream`, `${Math.round(ms)} ms`);
  }

  /** Looks for commands without an answer on an open stream. */
  checkWaiting() {
    if (!this.isOpen) return;
    for (const [id, waiting] of this.waiting) {
      if (performance.now() - waiting.sent <= this.context.limitMs) continue;
      this.waiting.delete(id);
      this.context.report.defect(
        `no answer to ${waiting.name} on the live stream`,
        `id ${id}, ${this.condition()}`,
      );
    }
  }

  /** What the client knows of its stream, for the report of a missing answer. */
  condition() {
    const quiet = Math.round(performance.now() - this.lastFrame);
    return [
      `${this.name}: ${this.frames} frames, the last one ${quiet} ms ago`,
      `${this.waiting.size} more commands wait`,
      `${this.socket.bufferedAmount} bytes not sent`,
    ].join(', ');
  }
}

/** Sends random messages with `client` until the end of the test. */
export async function randomMessages(context, client, random) {
  const { report } = context;
  const known = new Known();
  const presets = ((await client.get('presets')) ?? []).map((preset) => preset.id);
  const args = commands(random, known, presets);
  const witness = await startWitness(context, client);
  const accepted = new Map();
  const sockets = [];
  /** Streams that get no more messages and wait for their last answers. */
  let ending = [];
  let messages = 0;
  const close = (closed) => {
    for (const [name, number] of closed.accepted) accepted.set(name, (accepted.get(name) ?? 0) + number);
    closed.socket.close();
  };
  /** Closes the streams that have all answers, and reports the late ones. */
  const checkEnding = () => {
    for (const socket of ending) socket.checkWaiting();
    for (const socket of ending.filter((one) => one.isDone)) close(socket);
    ending = ending.filter((socket) => !socket.isDone);
  };
  while (Date.now() < context.end()) {
    if (sockets.length < SOCKETS) sockets.push(await connect(context, client, known, random));
    const index = random.below(sockets.length);
    const one = sockets[index];
    if (!one.isOpen || random.chance(0.002)) {
      sockets.splice(index, 1);
      // A stream lives a second or two. So one half of them waits for all
      // answers, and the other half closes with commands in work.
      if (ending.length < SOCKETS && random.chance(0.5)) ending.push(one);
      else close(one);
      continue;
    }
    if (one.waiting.size >= MAX_WAITING) {
      one.checkWaiting();
      checkEnding();
      await pause(1);
      continue;
    }
    messages += 1;
    const id = `r${messages}`;
    const changes = random.pick([0, 0, 0, 1, 1, 2]);
    let sent = message(random, known, args, id);
    if (changes === 0 && sent.type === 'cmd') {
      one.waiting.set(id, { name: sent.data.name, sent: performance.now() });
    }
    for (let change = 0; change < changes; change += 1) sent = mutate(random, sent);
    const raw = random.chance(0.01) && !one.waiting.has(id);
    const text = raw
      ? random.pick([...BROKEN_JSON, 'z'.repeat(300_000), new Uint8Array(300)])
      : JSON.stringify(sent);
    report.action(`${one.name}: ${text.slice(0, 500)}`);
    one.socket.send(text);
    if (messages % 10 > 0) continue;
    for (const socket of sockets) socket.checkWaiting();
    checkEnding();
    await pause(4);
  }
  // The last commands get their time for an answer.
  ending.push(...sockets);
  while (ending.length > 0) {
    await pause(50);
    checkEnding();
  }
  const slowest = (await client.get('diagnostics'))?.session?.history_wait_us?.max_us ?? 0;
  report.note(`the slowest write to the disk: ${Math.round(slowest / 1000)} ms`);
  witness.stop();
  report.count('messages', messages);
  report.note(`accepted commands: ${[...accepted].map(([name, number]) => `${name} ${number}`).join(', ')}`);
  return { messages, accepted };
}

/** Opens a stream with a correct or a wrong `hello`. */
async function connect(context, client, known, random) {
  const name = `client-${random.below(50)}`;
  const one = new Socket(context, client, known, name);
  if (!(await one.opened)) return one;
  const hello = {
    type: 'hello',
    data: {
      protocol: 'oosst.v1',
      client_id: name,
      client_name: 'random',
      want: random.pick([['*'], ['aim', 'shot'], ['*', 'preview']]),
      aim_encoding: random.pick(['binary', 'json']),
      resume: random.pick([
        undefined,
        { epoch: known.epoch, from_seq: { aim: 1, shot: 0, state: random.pick([0, 1e12]) } },
      ]),
    },
  };
  const wrong = random.chance(0.3);
  const changed = wrong ? mutate(random, mutate(random, hello)) : hello;
  const text = wrong && random.chance(0.2) ? random.pick(BROKEN_JSON) : JSON.stringify(changed);
  context.report.action(`${name}: ${text.slice(0, 500)}`);
  one.socket.send(text);
  return one;
}

/**
 * A second client that sends only correct messages. The wrong messages of
 * the other clients must not delay its answers or close its stream.
 */
async function startWitness(context, client) {
  const { report } = context;
  const socket = new WebSocket(`${client.base.replace('http', 'ws')}/api/v1/ws`, { headers: client.headers });
  let sent = null;
  let pongs = 0;
  let worst = 0;
  const fail = (text) => report.defect(`the second client: ${text}`);
  socket.onclose = () => fail('the station closed its stream');
  await new Promise((done) => {
    socket.onopen = done;
    socket.onerror = done;
  });
  const hello = { protocol: 'oosst.v1', client_id: 'witness', client_name: 'witness', want: ['*'] };
  socket.send(JSON.stringify({ type: 'hello', data: hello }));
  socket.onmessage = ({ data }) => {
    if (typeof data !== 'string' || !data.includes('"type":"pong"') || sent === null) return;
    const ms = performance.now() - sent;
    sent = null;
    pongs += 1;
    worst = Math.max(worst, ms);
  };
  const timer = setInterval(() => {
    if (sent !== null) {
      if (performance.now() - sent > context.limitMs) fail('no answer to a ping in time');
      return;
    }
    sent = performance.now();
    socket.send('{"type":"ping","data":{"t0":1}}');
  }, 200);
  return {
    stop() {
      clearInterval(timer);
      socket.onclose = null;
      socket.close();
      report.atLeast('answers to the pings of the second client', pongs, 10);
      report.note(`second client: ${pongs} answers, the slowest after ${Math.round(worst)} ms`);
    },
  };
}
