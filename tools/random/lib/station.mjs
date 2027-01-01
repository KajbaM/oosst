// Starts a station with its own data, and looks at how it ends.
import { spawn } from 'node:child_process';
import {
  closeSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  openSync,
  readdirSync,
  readFileSync,
  writeFileSync,
} from 'node:fs';
import { createServer } from 'node:net';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Client } from './client.mjs';

export const ROOT = resolve(fileURLToPath(import.meta.url), '../../../..');
export const SCENARIO = join(ROOT, 'testdata/scenarios/basic_ap10.json');

const START_LIMIT_MS = 60_000;
const STOP_LIMIT_MS = 20_000;
const FIRST_PORT = 18_700;
const LAST_PORT = 18_799;
let nextPort = FIRST_PORT;
const stations = [];

export const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** True when no other program uses the port. */
function isFree(port) {
  return new Promise((done) => {
    const server = createServer();
    server.once('error', () => done(false));
    server.listen(port, '0.0.0.0', () => server.close(() => done(true)));
  });
}

/** The next free port. Each station of a run gets another one. */
async function freePort() {
  while (nextPort <= LAST_PORT) {
    const port = nextPort++;
    if (await isFree(port)) return port;
  }
  throw new Error(`no free port from ${FIRST_PORT} to ${LAST_PORT}`);
}

/**
 * The threads of the station that run (R) or wait for the disk (D), and the
 * load of the computer. With many such programs, a late answer can come from
 * the computer and not from the station. Empty when the system cannot tell it.
 */
function busyThreads(pid) {
  try {
    const threads = readdirSync(`/proc/${pid}/task`).map((id) => {
      const [, name, state] = readFileSync(`/proc/${pid}/task/${id}/stat`, 'utf8').match(/\((.*)\) (\w)/);
      return state === 'S' ? null : `${name} ${state}`;
    });
    const load = readFileSync('/proc/loadavg', 'utf8').split(' ')[0];
    return `busy threads: [${threads.filter(Boolean).join(', ')}], load ${load},`;
  } catch {
    return '';
  }
}

/** Writes the scenario with a low frame rate, for a test with many stations. */
export function slowScenario(folder) {
  const scenario = JSON.parse(readFileSync(SCENARIO, 'utf8'));
  const path = join(folder, 'slow-scenario.json');
  writeFileSync(path, JSON.stringify({ ...scenario, fps: 30, camera: { frame_loop: 30 } }));
  return path;
}

export class Station {
  /**
   * @param {object} context the context of the run (`run.mjs`)
   * @param {string} name the name of the station and of its folder
   * @param {{hub?: boolean, scenario?: string, settings?: object}} options
   */
  constructor(context, name, { hub = false, scenario = SCENARIO, settings } = {}) {
    this.context = context;
    this.name = name;
    this.folder = join(context.data, name);
    this.log = join(context.out, `station-${name}.log`);
    this.devices = hub ? ['--hub'] : ['--simulate', scenario];
    stations.push(this);
    mkdirSync(this.folder, { recursive: true });
    if (settings) {
      const document = { schema: 'oosst.settings.v1', settings };
      writeFileSync(join(this.folder, 'app.json'), JSON.stringify(document));
    }
  }

  /** Starts the station and waits until it answers. The port stays the same after a kill. */
  async start() {
    this.port ??= await freePort();
    this.client = new Client(this.context.report, `http://127.0.0.1:${this.port}`, {
      limitMs: this.context.limitMs,
      busyThreads: () => busyThreads(this.child?.pid),
    });
    const log = openSync(this.log, 'a');
    // The station must never use the data of the user of this computer.
    const env = {
      ...process.env,
      HOME: this.folder,
      XDG_DATA_HOME: join(this.folder, 'data'),
      XDG_CONFIG_HOME: join(this.folder, 'config'),
      OOSST_HISTORY_PATH: join(this.folder, 'oosst.db'),
      OOSST_SETTINGS_PATH: join(this.folder, 'settings.json'),
      OOSST_APP_SETTINGS_PATH: join(this.folder, 'app.json'),
      OOSST_NO_TRAY: '1',
    };
    const options = ['--no-open', '--no-tray', '--port', String(this.port), ...this.devices];
    const child = spawn(this.context.binary, options, { env, stdio: ['ignore', log, log] });
    closeSync(log);
    this.child = child;
    this.ended = new Promise((done) => {
      child.once('error', (error) => done(String(error)));
      child.once('exit', (code, signal) => done(`code ${code}, signal ${signal}`));
    });
    this.ended.then((how) => {
      if (this.child !== child) return;
      this.child = null;
      this.context.report.defect(`the station ${this.name} ended`, how);
      // Each later answer would only repeat this defect.
      this.context.stopClock();
    });
    const end = Date.now() + START_LIMIT_MS;
    while (Date.now() < end && this.child) {
      if (await this.client.answers('/api/v1/info')) return;
      await pause(100);
    }
    throw new Error(`the station ${this.name} does not start, see ${this.log}`);
  }

  /** Ends the station at once, as a power cut of the program. */
  async kill() {
    const { child, ended } = this;
    this.child = null;
    child?.kill('SIGKILL');
    await ended;
  }

  /** Asks the station to end, as the service manager does. */
  async stop() {
    const { child, ended } = this;
    if (!child) return;
    this.child = null;
    child.kill('SIGTERM');
    const late = pause(STOP_LIMIT_MS).then(() => 'late');
    if ((await Promise.race([ended, late])) !== 'late') return;
    this.context.report.defect(`the station ${this.name} does not stop`, `after ${STOP_LIMIT_MS} ms`);
    child.kill('SIGKILL');
    await ended;
  }

  /** Looks for a panic and for internal errors in the log. */
  checkLog() {
    for (const line of readFileSync(this.log, 'utf8').split('\n')) {
      if (!/panicked|\bERROR\b/.test(line)) continue;
      // Without the time and the numbers, the same error is one defect.
      const text = line.replace(/^\S+\s+/, '').replace(/\d+/g, 'N');
      this.context.report.defect(`log of the station ${this.name}: ${text.slice(0, 250)}`);
    }
  }
}

/** Stops each station of the run and looks at its log. */
export async function stopAll() {
  await Promise.all(stations.map((station) => station.stop()));
  for (const station of stations) if (existsSync(station.log)) station.checkLog();
}

/** Copies the libraries of the stations to the logs, to look for the cause of a defect. */
export function keepLibraries(out) {
  for (const { folder, name } of stations) {
    const library = join(folder, 'oosst.db');
    if (existsSync(library)) copyFileSync(library, join(out, `library-${name}.db`));
  }
}
