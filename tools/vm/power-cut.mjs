// Power-cut test (NFR-REL-001, NFR-REL-009). See README.md, "Power-cut test".
//
// Usage: node tools/vm/power-cut.mjs [cuts] [instance]
//
// The script starts the Ubuntu VM on a copy-on-write overlay, so the disk
// of the VM does not change. A station records a simulator session in the
// guest, and a client on the host follows it. The script then kills QEMU
// with SIGKILL: the guest loses its page cache, as in a power cut. After
// the next boot it compares the library with what the client saw. A file
// without a sync is the control: it shows that the cut loses data.
import { spawn, execFile, execFileSync } from 'node:child_process';
import { once } from 'node:events';
import { copyFileSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';
const run = promisify(execFile),
  REPO = resolve(import.meta.dirname, '../..'),
  I = +process.argv[3] || 0,
  SSH = 12399 + I,
  P = 18420 + I,
  CUTS = +process.argv[2] || 5;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const V = `${process.env.OOSST_VM_DIR ?? `${process.env.HOME}/vms/oosst`}/ubuntu/`;
const D = mkdtempSync(join(tmpdir(), 'oosst-power-cut-'));
const S = [
  '-p',
  SSH,
  '-o',
  'StrictHostKeyChecking=no',
  '-o',
  'UserKnownHostsFile=/dev/null',
  '-o',
  'BatchMode=yes',
  '-o',
  'ConnectTimeout=3',
  '-o',
  'LogLevel=ERROR',
];
const ssh = (cmd) => run('ssh', [...S, 'test@127.0.0.1', cmd], { maxBuffer: 1e8 }).then((r) => r.stdout);
let vm, tunnel;
async function boot() {
  const t = Date.now();
  vm = spawn(
    'qemu-system-x86_64',
    [
      '-name',
      `oosst-powercut${I}`,
      '-cpu',
      'host',
      '-smp',
      '4',
      '-m',
      '2G',
      '-display',
      'none',
      '-machine',
      'q35,accel=kvm',
      '-drive',
      `file=${D}/overlay.qcow2,if=none,id=d0,format=qcow2`,
      '-device',
      'virtio-blk-pci,drive=d0,bootindex=0',
      '-drive',
      `file=${V}seed.img,if=none,id=s,format=raw,readonly=on`,
      '-device',
      'virtio-blk-pci,drive=s',
      '-netdev',
      `user,id=n0,hostfwd=tcp:127.0.0.1:${SSH}-:22`,
      '-device',
      'virtio-net-pci,netdev=n0',
    ],
    { stdio: 'inherit' },
  );
  for (;;) {
    try {
      await ssh('true');
      break;
    } catch {
      if (Date.now() - t > 120000) throw Error('no ssh');
      await wait(500);
    }
  }
  console.log(`  boot ${((Date.now() - t) / 1000).toFixed(1)} s`);
}
async function station() {
  await ssh(
    `mkdir -p ~/cut/d && cd ~/cut && export HOME=$PWD/d XDG_DATA_HOME=$PWD/d XDG_CONFIG_HOME=$PWD/d OOSST_HISTORY_PATH=$PWD/d/oosst.db OOSST_SETTINGS_PATH=$PWD/d/c.json OOSST_APP_SETTINGS_PATH=$PWD/d/a.json OOSST_NO_TRAY=1; setsid nohup ./pkg/ld-linux-x86-64.so.2 --library-path ./pkg ./pkg/oosst-station --simulate pkg/basic_ap10.json --no-open --no-tray --port ${P} >>log 2>&1 </dev/null & exit 0`,
  );
  tunnel = spawn('ssh', [...S, '-N', '-L', `127.0.0.1:${P}:127.0.0.1:${P}`, 'test@127.0.0.1'], {
    stdio: 'ignore',
  });
  for (let i = 0; ; i++) {
    try {
      return await get('/info');
    } catch (e) {
      if (i > 600) throw Error('station: ' + (await ssh('tail -20 ~/cut/log')));
      await wait(200);
    }
  }
}
const call = async (m, p, b) => {
  const r = await fetch(`http://127.0.0.1:${P}/api/v1${p}`, {
    method: m,
    headers: { 'content-type': 'application/json' },
    body: b && JSON.stringify(b),
  });
  const t = await r.text();
  if (!r.ok) throw Error(`${p} ${r.status} ${t}`);
  return t ? JSON.parse(t) : null;
};
const get = (p) => call('GET', p);
const cut = () => {
  const t = performance.now();
  vm.kill('SIGKILL');
  tunnel.kill('SIGKILL');
  return t;
};
/**
 * The time of the last two writes of the session actor. A slow disk makes the
 * trace loss longer by this time (NFR-REL-001).
 */
class Writes {
  #writes = [0, 0];
  #at = 0;
  /** The longest time between two answers: a write can end between them. */
  #step = 0;
  #stopped = false;
  async follow() {
    while (!this.#stopped) {
      const answer = await get('/diagnostics').catch(() => null);
      if (this.#stopped) return;
      const now = (answer?.session?.history_outbox?.in_flight_us ?? 0) / 1e6;
      if (answer) {
        if (now < this.#writes.at(-1)) this.#writes = [this.#writes.at(-1), now];
        else this.#writes[1] = now;
        const at = performance.now();
        if (this.#at) this.#step = Math.max(this.#step, (at - this.#at) / 1000);
        this.#at = at;
      }
      await wait(50);
    }
  }
  /** The limit of the trace loss in seconds, for a cut at `time`. */
  limit(time) {
    this.#stopped = true;
    // The actor can start or continue a write between the last answer and the cut.
    const unseen = (time - this.#at) / 1000;
    return 1 + this.#writes[0] + this.#writes[1] + 2 * this.#step + unseen;
  }
}
let bad = 0;
const check = (ok, text) => {
  console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${text}`);
  if (!ok) bad++;
};
process.on('exit', () => {
  vm?.kill('SIGKILL');
  tunnel?.kill('SIGKILL');
  rmSync(D, { recursive: true, force: true });
});
for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => process.exit(1));
// The station with the C library of the host: the guest has an older one.
const pack = join(D, 'pkg');
mkdirSync(pack);
execFileSync('strip', ['-o', join(pack, 'oosst-station'), join(REPO, 'target/debug/oosst-station')]);
for (const name of ['libgcc_s.so.1', 'libm.so.6', 'libc.so.6', 'ld-linux-x86-64.so.2'])
  copyFileSync(`/lib/x86_64-linux-gnu/${name}`, join(pack, name));
copyFileSync(join(REPO, 'testdata/scenarios/basic_ap10.json'), join(pack, 'basic_ap10.json'));
execFileSync('qemu-img', [
  'create',
  '-q',
  '-f',
  'qcow2',
  '-b',
  `${V}disk.qcow2`,
  '-F',
  'qcow2',
  join(D, 'overlay.qcow2'),
]);
try {
  await boot();
  await ssh('rm -rf ~/cut && mkdir ~/cut');
  await run('scp', ['-q', '-P', SSH, ...S.slice(2), '-r', pack, 'test@127.0.0.1:cut/']);
  await ssh('sync');
  await station();
  for (let c = 0; c < CUTS; c++) {
    const settings = (c + I) % 3 === 1,
      later = (c + I) % 3 === 2 ? Math.round(200 + Math.random() * 1500) : 0,
      need = 1 + (c % 2);
    console.log(
      `cut ${c}: ${settings ? 'after a settings change' : later ? `${later} ms after shot ${need}` : `at shot ${need}`}`,
    );
    const id =
      (
        await call('POST', '/session', {
          title: `cut ${c}`,
          target_id: 'issf_10m_air_pistol',
          input_mode: 'simulator',
        })
      )?.session_id ?? (await get('/session')).session_id;
    await ssh(`echo x > ~/cut/nosync${c}`);
    const shots = new Map();
    const writes = new Writes();
    writes.follow();
    let last = 0,
      limit = 1,
      value = null;
    await new Promise((done, fail) => {
      const ws = new WebSocket(`ws://127.0.0.1:${P}/api/v1/ws`);
      const timer = setTimeout(() => fail(Error('no shot in 180 s')), 180000);
      let busy = false;
      const end = () => {
        clearTimeout(timer);
        limit = writes.limit(cut());
        ws.onmessage = null;
        done();
      };
      ws.onopen = () =>
        ws.send(
          JSON.stringify({
            type: 'hello',
            data: {
              protocol: 'oosst.v1',
              client_id: 'cut',
              client_name: 'Cut',
              want: ['aim', 'shot'],
              aim_encoding: 'json',
              spike_delay: false,
            },
          }),
        );
      ws.onerror = () => {};
      ws.onmessage = async (m) => {
        const v = JSON.parse(m.data);
        if (v.type === 'aim' && v.data?.x_mm != null) last = Math.max(last, v.t_us);
        if (v.type === 'shot.created') {
          shots.set(v.data.number, v.data.score_tenths);
          if (shots.size >= need && !busy) {
            busy = true;
            if (later) {
              await wait(later);
            }
            if (settings) {
              value = 1000 + 100 * (c + 1);
              await call('PATCH', '/settings/app', { metrics: { control_time_ms: value } });
            }
            end();
          }
        }
      };
    });
    // On a busy computer, the end of QEMU takes time. Its disk stays locked until then.
    if (vm.exitCode === null && vm.signalCode === null) await once(vm, 'exit');
    await boot();
    const t = Date.now();
    await station();
    console.log(`  station start ${Date.now() - t} ms`);
    const d = (await get(`/history/sessions/${id}`)).snapshot;
    const stored = new Map(d.shots.map((s) => [s.number, s.score_tenths]));
    check(d.status === 'recovered', `session is ${d.status}`);
    check(
      [...shots].every(([n, s]) => stored.get(n) === s),
      `${shots.size} published shots, ${stored.size} stored`,
    );
    const q = await ssh(
      `python3 -c "import sqlite3;c=sqlite3.connect('cut/d/oosst.db');print(c.execute('pragma integrity_check').fetchone()[0], c.execute('select max(k.t1_us) from stream_chunk k join stream s on s.id=k.stream_id where s.session_id=? and s.kind like ?',('${id}','aim%')).fetchone()[0])"`,
    );
    const [ok, end] = q.trim().split(' ');
    check(ok === 'ok', `integrity_check ${ok}`);
    const lost = (last - +end) / 1e6;
    check(lost <= limit, `trace lost ${lost.toFixed(3)} s, limit ${limit.toFixed(3)} s`);
    if (settings) {
      const s = await get('/settings/app');
      const v = (s.settings ?? s).metrics.control_time_ms;
      check(v === value, `setting ${v}, expected ${value}`);
    }
    console.log(
      `  control: the file without a sync is ${(await ssh(`test -s ~/cut/nosync${c} && echo there || echo lost`)).trim()}`,
    );
    const diag = await get('/diagnostics');
    check(!diag.app_load_error && !diag.settings?.app_load_error, 'settings files load');
  }
  console.log((await ssh('grep -a "WARN\\|ERROR" ~/cut/log | tail -8; ls -la ~/cut/d')).slice(0, 2500));
} catch (e) {
  console.log('ERROR', e.message);
  bad++;
}
console.log(bad ? `${bad} FAILED` : 'ALL OK');
process.exit(bad ? 1 : 0);
