// Session files with one or two extreme numbers: the import refuses the
// file, or the station can read and change the session (FR-DATA-005).
import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { parse } from '../lib/client.mjs';
import { Station, pause } from '../lib/station.mjs';

const INTEGERS = [
  0n,
  -1n,
  1n,
  7n,
  2n ** 31n,
  -(2n ** 31n),
  2n ** 53n,
  -(2n ** 53n),
  2n ** 62n,
  2n ** 63n - 1n,
  -(2n ** 63n),
  10n ** 15n,
  -(10n ** 15n),
];
const REALS = [0, -1, 1, 7, 2 ** 31, 2 ** 53, 1e308, -1e308, 1e-308, 1e9, -1e9, 0.5];
/** The station reads these tables only for the setup, so a change there shows less. */
const SETUP_TABLES = ['target_definition', 'mode_preset', 'sqlite_stat1'];

const READS = [
  'history/sessions',
  'history/results',
  'sessions',
  'history/sessions/{id}',
  'history/sessions/{id}/metrics',
  'history/sessions/{id}/shots/1',
  'history/sessions/{id}/shots/3',
  'history/sessions/{id}/episodes/1',
  'history/sessions/{id}/traces?shots=1,2&before_ms=5000&after_ms=1000',
  'history/sessions/{id}/export.oosst',
  'sessions/{id}',
  'sessions/{id}/aim',
  'sessions/{id}/annotations',
  'sessions/{id}/episodes',
  'sessions/{id}/shots',
  'sessions/{id}/sound-events',
  'sessions/{id}/streams',
  'sessions/{id}/stats?scope=session',
  'sessions/{id}/stats?scope=series:1',
];
const CHANGES = {
  recompute: {},
  'shot-delay': { delay_us: 1000 },
  'exclude-shot': { shot_number: 1, excluded: true },
  'correct-shot': { shot_number: 1, x_mm: 1, y_mm: 2, scope: 'session' },
  recalibrate: { shot_number: 1, scope: 'session', change: { roll_deg: 1 } },
  'set-kind': { shot_number: 1, kind: 'sighter' },
};

export async function run(context) {
  const { random, report } = context;
  const station = new Station(context, 'lane');
  await station.start();
  const { client } = station;
  const files = [await recordSession(client, 'camera', 2), await recordSession(client, 'simulator', 3)];
  const own = new Set(((await client.get('history/sessions')) ?? []).map((session) => session.id));
  const path = join(context.data, 'changed.oosst');
  let imported = 0;
  let number = 0;
  context.startClock();
  while (Date.now() < context.end()) {
    number += 1;
    const words = changeFile(random, path, random.pick(files));
    if (words.length === 0) continue;
    report.action(`file ${number}: ${words.join(', ')}`);
    const bytes = readFileSync(path);
    const answer = await client.check('POST', '/api/v1/history/import?on_conflict=copy', bytes, {
      type: 'application/octet-stream',
      // The name of the column, without the value, so that equal defects are one.
      name: `import with a change of ${words.map((word) => word.split('=')[0]).join(' and ')}`,
    });
    if (answer.status >= 300) continue;
    imported += 1;
    const { id, status } = parse(answer.bytes) ?? {};
    // The change was not in the content of the session, for example in the
    // list of the migrations. The library has this session already.
    if (status === 'identical') continue;
    if (!id || own.has(id)) {
      report.defect('the import gives no new session', answer.bytes.toString().slice(0, 300));
      continue;
    }
    await readAndChange(client, id);
  }
  // A file with a defect can have its data in the folder of the logs.
  if (report.defects.size > 0)
    files.forEach((file, index) => writeFileSync(join(context.out, `base-${index}.oosst`), file));
  rmSync(path, { force: true });
  report.count('files', number);
  report.count('imported files', imported);
  report.atLeast('imported files', imported, context.seconds / 10);
  report.atLeast('refused files', number - imported, 1);
}

/** Records a session with at least `shots` shots and returns its file. */
async function recordSession(client, mode, shots) {
  await client.check('POST', '/api/v1/session', {
    title: mode,
    target_id: 'issf_10m_air_pistol',
    input_mode: mode,
    preset: 'free_training',
  });
  await client.command('session.start');
  const limit = Date.now() + 120_000;
  let session = null;
  while ((session?.shots?.length ?? 0) < shots) {
    if (Date.now() > limit) throw new Error(`the ${mode} session has no ${shots} shots after 120 s`);
    if (mode === 'simulator') await client.command('sim.shot');
    await pause(300);
    session = await client.get('session');
  }
  await pause(1500);
  await client.command('session.end');
  const file = await client.check('GET', `/api/v1/history/sessions/${session.session_id}/export.oosst`);
  if (file.status !== 200) throw new Error(`the export of the ${mode} session gives ${file.status}`);
  return file.bytes;
}

/** Writes `file` to `path` with one or two extreme numbers. Returns the changes. */
function changeFile(random, path, file) {
  writeFileSync(path, file);
  const database = new DatabaseSync(path, { enableForeignKeyConstraints: false });
  database.exec('PRAGMA journal_mode=DELETE');
  const words = [];
  for (let change = random.pick([1, 1, 2]); change > 0; change -= 1) {
    const word = changeValue(random, database);
    if (word) words.push(word);
  }
  database.close();
  return words;
}

function changeValue(random, database) {
  const tables = database
    .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'")
    .all()
    .map((row) => row.name)
    .filter((name) => database.prepare(`SELECT 1 FROM "${name}" LIMIT 1`).get())
    .filter((name) => !SETUP_TABLES.includes(name) || random.chance(0.2));
  const table = random.pick(tables);
  const columns = database
    .prepare(`PRAGMA table_info("${table}")`)
    .all()
    .filter(({ name, type }) => ['INTEGER', 'REAL'].includes(type) || name.endsWith('json'));
  const documents = columns.filter(({ name }) => name.endsWith('json'));
  if (columns.length === 0) return null;
  const { name, type } = random.pick(documents.length > 0 && random.chance(0.6) ? documents : columns);
  const rows = database.prepare(`SELECT rowid AS id FROM "${table}"`);
  rows.setReadBigInts(true);
  const row = random.pick(rows.all()).id;
  let value = random.pick(type === 'INTEGER' ? INTEGERS : REALS);
  let word = `${table}.${name}=${value}`;
  if (name.endsWith('json')) {
    const text = database.prepare(`SELECT "${name}" AS text FROM "${table}" WHERE rowid=?`).get(row).text;
    const changed = text === null ? null : changeDocument(random, text);
    if (!changed) return null;
    value = changed.text;
    word = `${table}.${name}:${changed.word}`;
  }
  try {
    database.prepare(`UPDATE "${table}" SET "${name}"=? WHERE rowid=?`).run(value, row);
  } catch {
    // The table itself refuses the value (CHECK), so no file can have it.
    return null;
  }
  return word;
}

/** Changes one number of a JSON document. Each field has the same chance, also one of a long list. */
function changeDocument(random, text) {
  const document = JSON.parse(text);
  const fields = new Map();
  collectNumbers(document, [], fields);
  if (fields.size === 0) return null;
  const field = random.pick([...fields.keys()].sort());
  const { parent, key } = random.pick(fields.get(field));
  const integer = Number.isInteger(parent[key]);
  const value = integer ? JSON.rawJSON(String(random.pick(INTEGERS))) : random.pick(REALS);
  parent[key] = value;
  return { text: JSON.stringify(document), word: `${field}=${JSON.stringify(value)}` };
}

function collectNumbers(value, names, fields) {
  for (const [key, child] of Object.entries(value ?? {})) {
    const path = Array.isArray(value) ? names : [...names, key];
    if (typeof child === 'number') {
      const field = path.join('.');
      fields.set(field, [...(fields.get(field) ?? []), { parent: value, key }]);
    } else if (typeof child === 'object') collectNumbers(child, path, fields);
  }
}

/** Uses the imported session as the UI does, then deletes it. */
async function readAndChange(client, id) {
  const read = () =>
    Promise.all(READS.map((route) => client.check('GET', `/api/v1/${route.replace('{id}', id)}`)));
  await read();
  for (const phase of (await client.get(`sessions/${id}/phases`)) ?? [])
    await client.check('GET', `/api/v1/sessions/${id}/stats?scope=phase:${phase.id}`);
  for (const [name, body] of Object.entries(CHANGES))
    await client.check('POST', `/api/v1/sessions/${id}/${name}`, body);
  await read();
  await client.check('DELETE', `/api/v1/history/sessions/${id}`);
}
