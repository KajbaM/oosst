/**
 * The e2e tests start each browser in the advanced mode of FR-UI-008, so
 * that a test of an advanced setting finds its control. `uiMode.spec.ts`
 * starts with an empty storage and tests the default `simple`.
 *
 * The storage state of Playwright holds origins, not ports. The list has
 * the station of the worker and the stations that the specs start on a fixed
 * offset of `OOSST_E2E_PORT`. A spec with a station on a free port calls
 * `startInAdvancedMode` for its page.
 */
import type { Page } from '@playwright/test';

export const UI_MODE_KEY = 'oosst.v1.view.ui_mode';

/** The offsets of the fixed station ports of the specs, from `OOSST_E2E_PORT`. */
const PORT_OFFSETS = [100, 200, 210, 300, 400, 500, 600, 700, 800, 900, 1000, 1100, 1200, 1300];

/** `port`: the station of the worker. `firstPort`: `OOSST_E2E_PORT`. */
export function advancedModeState(port: number, firstPort: number) {
  return {
    cookies: [],
    origins: [port, ...PORT_OFFSETS.map((offset) => firstPort + offset)].map((port) => ({
      origin: `http://127.0.0.1:${port}`,
      localStorage: [{ name: UI_MODE_KEY, value: 'advanced' }],
    })),
  };
}

/** Sets the advanced mode for each origin of the page, before each load. */
export async function startInAdvancedMode(page: Page): Promise<void> {
  await page.addInitScript((key) => {
    if (localStorage.getItem(key) === null) localStorage.setItem(key, 'advanced');
  }, UI_MODE_KEY);
}
