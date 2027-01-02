#!/usr/bin/env node
// Random tests of the station, the hub and the UI (docs/19 §2.9).
//
//   node tools/random/run.mjs <kind> [--seed n] [--seconds n]
//
// README.md in this folder tells the kinds, the options and the defects.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync, statSync } from 'node:fs';
import { networkInterfaces, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { Random } from './lib/random.mjs';
import { Report } from './lib/report.mjs';
import { ROOT, keepLibraries, stopAll } from './lib/station.mjs';

const KINDS = {
  rest: () => import('./kinds/rest.mjs'),
  ws: () => import('./kinds/ws.mjs'),
  files: () => import('./kinds/files.mjs'),
  hub: () => import('./kinds/hub.mjs'),
  ui: () => import('./kinds/ui.mjs'),
  ui3: () => import('./kinds/ui3.mjs'),
  'hub-ui': () => import('./kinds/hub-ui.mjs'),
  roles: () => import('./kinds/roles.mjs'),
  devices: () => import('./kinds/devices.mjs'),
  scenes: () => import('./kinds/scenes.mjs'),
  calibration: () => import('./kinds/calibration.mjs'),
  settings: () => import('./kinds/settings.mjs'),
  sessions: () => import('./kinds/sessions.mjs'),
};
/** The LAN address in the sandbox, which has no network of its own. */
const SANDBOX_ADDRESS = '10.9.9.1';

const USAGE = `node tools/random/run.mjs <${Object.keys(KINDS).join('|')}|all> [options]
  --seed <n>        seed of the random numbers (default: the time)
  --seconds <n>     duration of the random part (default: 60)
  --limit-ms <n>    an answer after this time is a defect (default: 3000)
  --station <path>  the station (default: the newest one of target/release and target/debug)
  --out <folder>    folder of the logs (default: target/random/<kind>-<seed>)`;

function options() {
  const { values, positionals } = parseArgs({
    allowPositionals: true,
    options: {
      seed: { type: 'string', default: String(Math.floor(Date.now() / 1000) % 1_000_000) },
      seconds: { type: 'string', default: '60' },
      'limit-ms': { type: 'string', default: '3000' },
      station: { type: 'string' },
      out: { type: 'string' },
    },
  });
  const [kind] = positionals;
  const numbers = [values.seed, values.seconds, values['limit-ms']].map(Number);
  if (positionals.length !== 1 || !(kind in KINDS || kind === 'all') || !numbers.every(Number.isSafeInteger))
    throw new Error(USAGE);
  if (kind === 'all' && values.out) throw new Error('--out is only for one kind');
  const [seed, seconds, limitMs] = numbers;
  return { kind, seed, seconds, limitMs, station: values.station ?? newestStation(), out: values.out };
}

/** The station that cargo built last. */
function newestStation() {
  const target = process.env.CARGO_TARGET_DIR ?? join(ROOT, 'target');
  const name = process.platform === 'win32' ? 'oosst-station.exe' : 'oosst-station';
  const built = ['release', 'debug'].map((profile) => join(target, profile, name)).filter(existsSync);
  if (built.length === 0)
    throw new Error(`no station in ${target}: run cargo build --release -p oosst-station`);
  return built.sort((a, b) => statSync(b).mtimeMs - statSync(a).mtimeMs)[0];
}

/**
 * Runs this program again in a sandbox without devices and without a
 * network, when `bwrap` works here. Thus no test can use the camera, the
 * microphone or the network of this computer. Returns the exit code, or
 * `null` without a sandbox.
 */
function runInSandbox(args, folders) {
  if (process.platform !== 'linux' || process.env.OOSST_RANDOM_SANDBOX) return null;
  const sandbox = [
    ...['--ro-bind', '/', '/', '--dev', '/dev', '--proc', '/proc', '--tmpfs', '/run/user'],
    ...folders.flatMap((folder) => ['--bind', folder, folder]),
    ...['--unshare-user', '--uid', '0', '--gid', '0', '--cap-add', 'CAP_NET_ADMIN'],
    ...['--unshare-net', '--unshare-pid', '--die-with-parent', '--'],
    ...['sh', '-c', `ip addr add ${SANDBOX_ADDRESS}/24 dev lo && exec "$@"`, 'sh'],
  ];
  if (spawnSync('bwrap', [...sandbox, 'true']).status !== 0) {
    console.log('no sandbox: bwrap does not run here. The stations use only simulated devices.');
    return null;
  }
  const env = { ...process.env, OOSST_RANDOM_SANDBOX: '1' };
  return spawnSync('bwrap', [...sandbox, process.execPath, ...args], { stdio: 'inherit', env }).status ?? 1;
}

/**
 * The place of the data of the stations. An answer to a command waits for
 * the disk (NFR-REL-001), and another program can keep the disk busy for
 * seconds. Thus the data are in memory when the system has such a folder:
 * a late answer then comes from the station.
 */
const dataRoot = () => (existsSync('/dev/shm') ? '/dev/shm' : tmpdir());

/** An address of this computer that is not loopback, for the kind `roles`. */
function lanAddress() {
  if (process.env.OOSST_RANDOM_SANDBOX) return SANDBOX_ADDRESS;
  const addresses = Object.values(networkInterfaces()).flat();
  return addresses.find((address) => address.family === 'IPv4' && !address.internal)?.address;
}

/** Runs one kind and returns the exit code. */
async function runKind({ kind, seed, seconds, limitMs, station, out }, data) {
  const report = new Report(out, `${kind} seed ${seed}`);
  report.note(`${seconds} s with ${station}, logs in ${out}`);
  let end = Infinity;
  const context = {
    report,
    random: new Random(seed),
    seconds,
    limitMs,
    binary: station,
    out,
    data,
    lanAddress: lanAddress(),
    /** Starts the time of the random part. Before it, `end` has no limit. */
    startClock: () => (end = Date.now() + seconds * 1000),
    stopClock: () => (end = 0),
    end: () => end,
  };
  try {
    const { run } = await KINDS[kind]();
    await run(context);
  } catch (error) {
    report.defect(`the test stopped: ${error.message}`, error.stack);
  }
  await stopAll();
  if (report.defects.size > 0) keepLibraries(out);
  const code = report.finish();
  if (code !== 0) report.note(`again: node tools/random/run.mjs ${kind} --seed ${seed} --seconds ${seconds}`);
  await report.close();
  return code;
}

async function main() {
  const chosen = options();
  if (chosen.kind === 'all') {
    const codes = Object.keys(KINDS).map((kind) => {
      const args = process.argv.slice(2).map((argument) => (argument === 'all' ? kind : argument));
      if (!args.includes('--seed')) args.push('--seed', String(chosen.seed));
      return spawnSync(process.execPath, [fileURLToPath(import.meta.url), ...args], { stdio: 'inherit' })
        .status;
    });
    return codes.every((code) => code === 0) ? 0 : 1;
  }
  const out = resolve(chosen.out ?? join(ROOT, 'target/random', `${chosen.kind}-${chosen.seed}`));
  if (!process.env.OOSST_RANDOM_SANDBOX) rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  const args = [fileURLToPath(import.meta.url), chosen.kind, '--seed', String(chosen.seed)];
  args.push('--seconds', String(chosen.seconds), '--limit-ms', String(chosen.limitMs));
  args.push('--station', resolve(chosen.station), '--out', out);
  const data = process.env.OOSST_RANDOM_DATA ?? mkdtempSync(join(dataRoot(), 'oosst-random-'));
  process.env.OOSST_RANDOM_DATA = data;
  process.env.TMPDIR = data;
  const code = runInSandbox(args, [out, data]) ?? (await runKind({ ...chosen, out }, data));
  if (!process.env.OOSST_RANDOM_SANDBOX)
    rmSync(data, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  return code;
}

main().then(
  (code) => process.exit(code),
  (error) => {
    console.error(error.message);
    process.exit(2);
  },
);
