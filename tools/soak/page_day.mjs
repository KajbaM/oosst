#!/usr/bin/env node
// Pages that stay open for a day with many sessions (docs/19 §2.7).
//
//   node tools/soak/page_day.mjs <station binary> <new folder> [minutes] [port] [sessions]
//
// `session_day.py` looks at the station. This program looks at the browser:
// a tablet at the lane shows the same page for hours. It opens the Live view,
// the coach view and the History, and runs sessions with the simulated camera
// one after the other. After each session it reads, for each page, the memory
// after a garbage collection, the DOM nodes and the event listeners.
//
// The exit code is 1 when a page has an error, or when the memory, the nodes
// or the listeners grow from session to session. Each session has the same
// length, so a page needs the same at the end of each of them. Only the
// History list gets one row for each session.
import { spawn } from 'node:child_process';
import { mkdirSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(fileURLToPath(import.meta.url), '../../..');
const { chromium } = createRequire(join(ROOT, 'web/package.json'))('@playwright/test');

const PAGES = { Live: '', Coach: 'coach', History: '#history' };
/** The sessions before the first value: caches and compiled code grow first. */
const WARM_UP = 3;
/**
 * The growth for each session that is too much. In sessions of 30 s, a page
 * grows by 50 to 100 KiB: the compiled code of the page, the network log of
 * the test browser and the new row of the History list. A page that keeps
 * each aim message grows by 300 KiB or more.
 */
const LIMITS = { heapKib: 150, nodes: 60, listeners: 20 };

const [binary, folderName, minutes = '30', port = '18595', count = '15'] = process.argv.slice(2);
if (!folderName) {
  console.error('node tools/soak/page_day.mjs <station binary> <new folder> [minutes] [port] [sessions]');
  process.exit(2);
}
const folder = resolve(folderName);
const sessions = Number(count);
const seconds = (Number(minutes) * 60) / sessions;
const base = `http://127.0.0.1:${port}`;
const pause = (ms) => new Promise((done) => setTimeout(done, ms));
const problems = [];

async function call(method, path, body) {
  const response = await fetch(`${base}/api/v1${path}`, {
    method,
    headers: { 'content-type': 'application/json' },
    body: body && JSON.stringify(body),
  });
  const text = await response.text();
  if (!response.ok) throw new Error(`${method} ${path}: ${response.status} ${text.slice(0, 300)}`);
  return text ? JSON.parse(text) : null;
}

function startStation() {
  mkdirSync(folder);
  const scenario = JSON.parse(readFileSync(join(ROOT, 'testdata/scenarios/basic_ap10.json'), 'utf8'));
  scenario.duration_s = Math.ceil(Number(minutes) * 60) + 600;
  scenario.shots.count = Math.ceil(scenario.duration_s / 8);
  scenario.events = [];
  const path = join(folder, 'day.json');
  writeFileSync(path, JSON.stringify(scenario));
  const log = openSync(join(folder, 'station.log'), 'w');
  const env = {
    ...process.env,
    HOME: folder,
    XDG_DATA_HOME: join(folder, 'data'),
    XDG_CONFIG_HOME: join(folder, 'config'),
    OOSST_HISTORY_PATH: join(folder, 'oosst.db'),
    OOSST_SETTINGS_PATH: join(folder, 'settings.json'),
    OOSST_APP_SETTINGS_PATH: join(folder, 'app.json'),
    OOSST_NO_TRAY: '1',
  };
  return spawn(binary, ['--no-open', '--no-tray', '--port', port, '--simulate', path], {
    env,
    stdio: ['ignore', log, log],
  });
}

/** What a page holds now. The garbage collection leaves only what it still uses. */
async function measure(cdp) {
  for (let pass = 0; pass < 2; pass += 1) await cdp.send('HeapProfiler.collectGarbage');
  const { metrics } = await cdp.send('Performance.getMetrics');
  const value = (name) => metrics.find((metric) => metric.name === name).value;
  return {
    heapKib: Math.round(value('JSHeapUsedSize') / 1024),
    nodes: value('Nodes'),
    listeners: value('JSEventListeners'),
  };
}

/** The slope of the values: the median of the slopes of all pairs. One outlier does not change it. */
function slope(values) {
  const slopes = values.flatMap((later, j) => values.slice(0, j).map((first, i) => (later - first) / (j - i)));
  slopes.sort((a, b) => a - b);
  return slopes[Math.floor(slopes.length / 2)] ?? 0;
}

const station = startStation();
let browser;
try {
  for (let tries = 0; ; tries += 1) {
    if (await call('GET', '/info').catch(() => null)) break;
    if (tries > 100) throw new Error(`the station did not start: ${join(folder, 'station.log')}`);
    await pause(100);
  }
  browser = await chromium.launch();
  const pages = [];
  for (const [name, view] of Object.entries(PAGES)) {
    // A context of its own gives each page a process of its own.
    const context = await browser.newContext({ viewport: { width: 1180, height: 820 } });
    const page = await context.newPage();
    page.on('pageerror', (error) => problems.push(`${name}: ${error.message}`));
    await page.goto(`${base}/${view}`);
    const cdp = await context.newCDPSession(page);
    await cdp.send('Performance.enable');
    pages.push({ name, page, cdp, values: [] });
  }
  for (let index = 1; index <= sessions; index += 1) {
    const session = { title: `Day ${index}`, target_id: 'issf_10m_air_pistol', input_mode: 'camera' };
    await call('POST', '/session', session);
    if ((await call('GET', '/session')).status === 'created')
      await call('POST', '/session/action', { name: 'session.start', args: {} });
    await pause(seconds * 1000);
    await call('POST', '/session/action', { name: 'session.end', args: {} });
    await pause(3000);
    const shots = (await call('GET', '/session')).shots.length;
    const columns = [];
    for (const entry of pages) {
      const value = await measure(entry.cdp);
      entry.values.push(value);
      columns.push(`${entry.name} ${value.heapKib} KiB ${value.nodes} nodes ${value.listeners} listeners`);
    }
    console.log(`session ${String(index).padStart(2)}  shots ${shots}  ${columns.join('  |  ')}`);
  }
  for (const { name, values } of pages) {
    for (const [key, limit] of Object.entries(LIMITS)) {
      const growth = slope(values.slice(WARM_UP).map((value) => value[key]));
      console.log(`${name}: ${key} ${growth.toFixed(1)} for each session (limit ${limit})`);
      if (growth > limit) problems.push(`${name}: ${key} grows by ${growth.toFixed(1)} for each session`);
    }
  }
} catch (error) {
  problems.push(error.stack);
} finally {
  await browser?.close();
  station.kill('SIGTERM');
}
console.log(problems.join('\n') || 'all checks passed');
process.exit(problems.length ? 1 : 0);
