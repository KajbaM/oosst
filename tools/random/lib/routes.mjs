// The routes of the station, from the table of docs/17 §4.10. A station test
// compares this table with the router, so a new route is in the random tests
// without a change here.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { ROOT } from './station.mjs';

/** Each route as `{method, path, role}`. `role` is `public`, `read`, `coach` or `owner`. */
export function readRoutes() {
  const document = readFileSync(join(ROOT, 'docs/design/17-api-and-protocol.md'), 'utf8');
  const table = document.split('### 4.10 Route table')[1]?.split('Planned routes.')[0] ?? '';
  const routes = [];
  for (const line of table.split('\n')) {
    const path = line.match(/^\| `(\/[^`]*)` \|/)?.[1];
    if (!path) continue;
    for (const [, method, role] of line.matchAll(/`([A-Z]+)` (public|read|coach|owner)/g))
      routes.push({ method, path, role });
  }
  if (routes.length < 100) throw new Error(`docs/17 §4.10 has only ${routes.length} readable routes`);
  return routes;
}
