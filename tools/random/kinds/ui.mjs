// Random clicks, keys and values of one visitor of the station UI.
import { Station } from '../lib/station.mjs';
import { Visitor, startBrowser } from '../lib/visitor.mjs';

export async function run(context) {
  const station = new Station(context, 'lane');
  await station.start();
  const browser = await startBrowser();
  // A phone has other menus than a computer.
  const size = context.random.chance(0.3) ? { width: 390, height: 844 } : { width: 1366, height: 768 };
  context.report.note(`window of ${size.width} x ${size.height}`);
  const visitor = new Visitor(context, context.random, station.client.base, 'visitor');
  await visitor.open(browser, size);
  context.startClock();
  await visitor.play();
  await browser.close();
  context.report.count('actions', visitor.actions);
  context.report.atLeast('actions', visitor.actions, context.seconds);
}
