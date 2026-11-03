/// <reference types="node" />
import { randomUUID } from 'node:crypto';
import { copyFileSync, existsSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join } from 'node:path';
import { defineConfig, devices } from '@playwright/test';

const fixtureId = randomUUID();
const fixtureSettings = join(tmpdir(), `oosst-e2e-${fixtureId}.json`);
const userSettings =
  process.env.OOSST_SETTINGS_PATH ??
  join(process.env.XDG_CONFIG_HOME ?? join(homedir(), '.config'), 'oosst', 'station-settings.v1.json');
if (existsSync(userSettings)) copyFileSync(userSettings, fixtureSettings);

export default defineConfig({
  testDir: './e2e',
  use: { baseURL: 'http://127.0.0.1:18080', ...devices['Desktop Chrome'] },
  webServer: {
    command: 'cargo run --manifest-path ../Cargo.toml -p oosst-station -- --no-open',
    url: 'http://127.0.0.1:18080/api/v1/info',
    env: {
      OOSST_PORT: '18080',
      OOSST_SETTINGS_PATH: fixtureSettings,
      OOSST_HISTORY_PATH: join(tmpdir(), `oosst-e2e-${fixtureId}.db`),
      OOSST_APP_SETTINGS_PATH: join(tmpdir(), `oosst-e2e-${fixtureId}-app.json`),
    },
    reuseExistingServer: false,
    timeout: 120_000,
  },
});
