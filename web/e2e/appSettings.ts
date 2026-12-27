import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';

/**
 * Makes the app settings file of a test station and returns its path.
 * Free training then starts with practice shots, because most tests count
 * them from the first shot. `sighters.spec.ts` tests the default
 * (FR-SES-005). An existing file stays, so a station can start again.
 */
export function practiceAppSettings(path: string): string {
  if (existsSync(path)) return path;
  mkdirSync(dirname(path), { recursive: true });
  const settings = { session: { start_with_sighters: false } };
  writeFileSync(path, JSON.stringify({ schema: 'oosst.settings.v2', changes_only: true, settings }));
  return path;
}
