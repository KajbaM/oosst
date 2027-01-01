// Three visitors use one station at the same time, and three more pages
// only watch. At the end, each page that watches must show the same as a
// page that loads again (A6, FR-NET-002).
import { Station, pause } from '../lib/station.mjs';
import { Visitor, startBrowser } from '../lib/visitor.mjs';

const VISITORS = 3;
/**
 * A page that nobody touches has no filter and no open session of its own.
 * So each difference to a page that loads again is an update that it missed.
 */
const WATCHED = { 'Live view': '', 'coach view': 'coach', History: '#history' };
/** A page with an older state after this time is stale, and not slow. */
const SETTLE_LIMIT_MS = 15_000;

export async function run(context) {
  const { random, report } = context;
  const station = new Station(context, 'lane');
  await station.start();
  const { base } = station.client;
  const browser = await startBrowser();
  const visitors = Array.from(
    { length: VISITORS },
    (_, index) => new Visitor(context, random.fork(index), base, `visitor ${index + 1}`),
  );
  for (const visitor of visitors) await visitor.open(browser);
  const watchers = [];
  for (const [name, view] of Object.entries(WATCHED)) {
    const watcher = new Visitor(context, random.fork(VISITORS + watchers.length), base, `watcher of ${name}`);
    await watcher.open(browser);
    if (view) await watcher.page.goto(`${base}/${view}`);
    watchers.push({ name, view, watcher });
  }
  context.startClock();
  await Promise.all(visitors.map((visitor) => visitor.play()));
  await lastSession(context, station.client);
  for (const watched of watchers) await comparePage(watched, base);
  await browser.close();
  const actions = visitors.reduce((sum, visitor) => sum + visitor.actions, 0);
  report.count('actions', actions);
  report.atLeast('actions', actions, context.seconds * 2);
}

/**
 * The visitors can change stored sessions, and an open History page shows
 * such a change after Refresh only. So nobody touches this last session: a
 * hold without a shot, a shot, and the end. Each page that watches must
 * follow it, also after all the input before it.
 */
async function lastSession(context, client) {
  await client.command('session.end');
  await discardedSessionIsGone(client);
  await client.json('POST', '/api/v1/session', {
    title: 'last',
    target_id: 'issf_10m_air_pistol',
    input_mode: 'simulator',
    // Without it, the session gets the preset of the last session, and its phase can be closed for shots.
    preset: 'free_training',
  });
  await client.command('session.start');
  await pause(4000);
  await client.command('sim.shot');
  for (let tries = 0; tries < 40 && !(await client.get('session'))?.shots?.length; tries += 1)
    await pause(250);
  await pause(3000);
  await client.command('session.end');
  const { title, shots } = await client.get('session');
  if (title !== 'last') throw new Error(`the last session has the title ${title}`);
  // A visitor can set a limit that refuses each shot. The pages then still
  // have to follow the session and its hold.
  context.report.count('shots of the last session', shots.length);
}

/** A discarded session disappears after its undo time. */
async function discardedSessionIsGone(client) {
  for (let tries = 0; tries < 120; tries += 1) {
    if ((await client.get('session'))?.status !== 'discarded') return;
    await pause(500);
  }
  throw new Error('the discarded session does not disappear after 60 s');
}

/** Compares a page that watched with a new page of the same browser profile. */
async function comparePage({ name, view, watcher }, base) {
  const fresh = await watcher.openSecondPage();
  await fresh.goto(`${base}/${view}`);
  const end = Date.now() + SETTLE_LIMIT_MS;
  let different;
  do {
    const [own, other] = [await Visitor.shown(watcher.page), await Visitor.shown(fresh)];
    different = Object.keys(own)
      .filter((key) => JSON.stringify(own[key]) !== JSON.stringify(other[key]))
      .map(
        (key) =>
          `${key}: ${JSON.stringify(own[key]).slice(0, 600)}, after a reload ${JSON.stringify(other[key]).slice(0, 600)}`,
      );
  } while (different.length > 0 && Date.now() < end);
  if (different.length > 0) watcher.defect(`the ${name} is stale`, different.join('\n  '));
  watcher.context.report.count(`shots in the ${name}`, (await Visitor.shown(fresh)).shots.length);
  await fresh.close();
}
