// Random clicks, keys and values on the page of a range hub with 3 lanes.
// The third lane is not paired, so the page also shows its pairing form.
import { Visitor, startBrowser } from '../lib/visitor.mjs';
import { startRange } from './hub.mjs';

export async function run(context) {
  const { hub, lanes } = await startRange(context, { paired: 2 });
  for (const { client } of lanes) {
    await client.json('POST', '/api/v1/session', {
      title: 'random',
      target_id: 'issf_10m_air_pistol',
      input_mode: 'simulator',
    });
  }
  const browser = await startBrowser();
  const visitor = new Visitor(context, context.random, hub.client.base, 'visitor');
  await visitor.open(browser);
  context.startClock();
  // The hub has no session of its own. Its lanes get the commands of the page.
  await visitor.play({ sessions: false });
  await browser.close();
  for (const station of [hub, ...lanes]) await station.client.get('info');
  context.report.count('actions', visitor.actions);
  context.report.atLeast('actions', visitor.actions, context.seconds);
}
