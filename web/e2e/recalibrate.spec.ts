import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { copyFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { practiceAppSettings } from './appSettings';

// Recalibration of a stored session in History (FR-CAL-014, FR-DATA-007,
// docs/13 §6.4). The test starts its own station on a copy of the
// version-1 history fixture, so no session of another test can refuse a
// calibration change. Simulator sessions have no raw detections, so the
// station refuses each recalibration with 409. The restore and the roll
// tests make the session detail report raw detections and answer the
// recalibration request with a docs/17 §4.4 result. They check the request
// that the panel sends and the reload of the session.
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 400;
const base = `http://127.0.0.1:${port}`;
const target = 'issf_10m_air_pistol';
const v1Session = '01a1b256-0762-7213-94cc-9b31fb14ea9c';

let station: ChildProcess | null = null;

// The page reads the session detail again after a recalibration. When the
// test ends during that read, the route handler of `withRawDetections`
// fetches from a closed page, and Playwright fails the test. Remove the
// handlers first and ignore their errors.
test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
});

test.beforeAll(async ({ request }) => {
  const id = randomUUID();
  const history = join(tmpdir(), `oosst-e2e-recalibrate-${id}.db`);
  copyFileSync(join(process.cwd(), '..', 'testdata', 'storage', 'history-v1.db'), history);
  station = spawn(
    join(process.cwd(), '..', 'target', 'debug', 'oosst-station'),
    ['--no-open', '--port', String(port)],
    {
      env: {
        ...process.env,
        OOSST_PORT: String(port),
        OOSST_HISTORY_PATH: history,
        OOSST_SETTINGS_PATH: join(tmpdir(), `oosst-e2e-recalibrate-${id}.json`),
        OOSST_APP_SETTINGS_PATH: practiceAppSettings(join(tmpdir(), `oosst-e2e-recalibrate-${id}-app.json`)),
      },
      stdio: 'ignore',
    },
  );
  await expect
    .poll(async () => (await request.get(`${base}/api/v1/info`).catch(() => null))?.ok() ?? false, {
      timeout: 30_000,
    })
    .toBe(true);
});

test.afterAll(() => {
  station?.kill();
  station = null;
});

/** An ended simulator session with at least two shots. Returns its id and the last shot number. */
async function endedSession(request: APIRequestContext, title: string) {
  await request.post(`${base}/api/v1/session/action`, { data: { name: 'session.end' } });
  const created = await request.post(`${base}/api/v1/session`, {
    data: { title, target_id: target, input_mode: 'simulator' },
  });
  expect(created.ok()).toBe(true);
  const id = ((await created.json()) as { session_id: string }).session_id;
  await expect
    .poll(
      async () => {
        await request.post(`${base}/api/v1/session/action`, { data: { name: 'sim.shot' } });
        return ((await (await request.get(`${base}/api/v1/session`)).json()) as { shots: unknown[] }).shots
          .length;
      },
      { timeout: 60_000, intervals: [250] },
    )
    .toBeGreaterThanOrEqual(2);
  expect((await request.post(`${base}/api/v1/session/action`, { data: { name: 'session.end' } })).ok()).toBe(
    true,
  );
  const detail = (await (await request.get(`${base}/api/v1/history/sessions/${id}`)).json()) as {
    snapshot: { shots: { number: number }[] };
  };
  return { id, last: detail.snapshot.shots.at(-1)!.number };
}

/**
 * The session detail reports raw detections and the profile `profileId`.
 * Returns the number of detail reads.
 */
async function withRawDetections(page: Page, id: string, profileId: string | null) {
  const reads = { count: 0 };
  await page.route(`**/api/v1/history/sessions/${id}`, async (route) => {
    reads.count += 1;
    const detail = (await (await route.fetch()).json()) as Record<string, unknown>;
    await route.fulfill({ json: { ...detail, raw_detections: true, calibration_profile_id: profileId } });
  });
  return reads;
}

/** Answers the recalibration with a docs/17 §4.4 result. Returns the request bodies. */
async function recalibrationResult(page: Page, id: string, moved: number[]) {
  const bodies: unknown[] = [];
  await page.route(`**/api/v1/sessions/${id}/recalibrate`, (route) => {
    bodies.push(route.request().postDataJSON());
    return route.fulfill({
      json: { scope: 'session', first_shot: moved[0], from_us: null, versions: [], moved_shots: moved },
    });
  });
  return bodies;
}

/** Opens the panel for session `title`, with shot `shot` selected when given. */
async function openPanel(page: Page, title: string, shot?: number) {
  await page.goto(`${base}/`);
  await page.getByRole('tab', { name: 'History' }).click();
  await page
    .getByRole('button', { name: new RegExp(title) })
    .first()
    .click();
  await expect(page.getByRole('heading', { name: title, exact: true })).toBeVisible();
  if (shot !== undefined) {
    await page.getByRole('button', { name: `Replay shot ${shot}`, exact: true }).click();
    await expect(page.getByRole('heading', { name: `Shot ${shot} replay`, exact: true })).toBeVisible();
  }
  await page.getByRole('button', { name: 'Recalibrate', exact: true }).click();
  return page.getByRole('form', { name: 'Recalibrate session' });
}

test('FR-CAL-014 a version-1 session in History allows only a zero correction', async ({ page }) => {
  const panel = await openPanel(page, 'v1 fixture ended');
  await expect(panel.getByRole('status')).toHaveText(
    'This session has no raw detections. Only a zero correction is possible. Use Adjust shot.',
  );
  await panel.getByLabel('Change the values').check();
  await panel.getByLabel('Roll (degrees)').fill('2');
  await expect(panel.getByRole('button', { name: 'Apply recalibration' })).toBeDisabled();

  // A stale detail: the station refuses the request with 409, and the panel shows its message.
  await withRawDetections(page, v1Session, null);
  await page.getByRole('button', { name: 'Refresh history' }).click();
  await expect(panel.getByRole('status')).toHaveCount(0);
  await panel.getByLabel('Change the values').check();
  await panel.getByLabel('Roll (degrees)').fill('2');
  const refused = page.waitForResponse((response) => response.url().endsWith(`/${v1Session}/recalibrate`));
  await panel.getByRole('button', { name: 'Apply recalibration' }).click();
  expect((await refused).status()).toBe(409);
  await expect(panel.getByRole('alert')).toHaveText(
    'Could not recalibrate: This session has no raw detections: only a zero correction (correct a shot) is possible',
  );
});

test('FR-CAL-014 History restores an earlier calibration version for the whole session', async ({
  page,
  request,
}) => {
  const title = `Recalibrate restore ${randomUUID().slice(0, 8)}`;
  const { id } = await endedSession(request, title);
  // Two new versions of the current profile: the earlier one has roll 3.
  type Current = { profile: { id: string }; version: { id: string } };
  const patch = async (data: Record<string, unknown>) => {
    const response = await request.patch(`${base}/api/v1/calibration-profiles/current`, {
      data: { target_id: target, ...data },
    });
    expect(response.ok()).toBe(true);
    return (await response.json()) as Current;
  };
  const earlier = await patch({ roll_deg: 3 });
  const later = await patch({ roll_deg: 4 });
  expect(later.version.id).not.toBe(earlier.version.id);

  const reads = await withRawDetections(page, id, earlier.profile.id);
  const bodies = await recalibrationResult(page, id, [1, 2]);
  const panel = await openPanel(page, title, 1);
  await expect(panel).toContainText('The station calculates the shots and traces in the scope again');
  await expect(panel.getByLabel('From shot 1 to the end of the session')).toBeVisible();
  await panel.getByLabel('All shots in this session').check();
  const version = panel.getByLabel('Calibration version');
  await expect(version).toHaveValue(later.version.id);
  await version.selectOption(earlier.version.id);
  const before = reads.count;
  await panel.getByRole('button', { name: 'Apply recalibration' }).click();

  await expect(panel).toHaveCount(0);
  expect(bodies).toEqual([{ shot_number: 1, scope: 'session', version_id: earlier.version.id }]);
  // The view loads the session again and shows the moved shots and the new total.
  await expect.poll(() => reads.count).toBeGreaterThan(before);
  const detail = (await (await request.get(`${base}/api/v1/history/sessions/${id}`)).json()) as {
    analysis: { total_tenths: number };
  };
  await expect(page.getByRole('status').filter({ hasText: 'Recalibration applied' })).toHaveText(
    `Recalibration applied: 2 shots moved. Total: ${(detail.analysis.total_tenths / 10).toFixed(1)}.`,
  );
});

test('FR-CAL-014 History applies a roll change to the whole session', async ({ page, request }) => {
  const title = `Recalibrate roll ${randomUUID().slice(0, 8)}`;
  const { id, last } = await endedSession(request, title);
  await withRawDetections(page, id, null);
  const bodies = await recalibrationResult(page, id, [1, 2, 3]);
  const panel = await openPanel(page, title, last);
  await panel.getByLabel('All shots in this session').check();
  await panel.getByLabel('Change the values').check();
  const apply = panel.getByRole('button', { name: 'Apply recalibration' });
  await expect(apply).toBeDisabled();

  // The roll range comes from the settings schema (−45..45).
  const roll = panel.getByLabel('Roll (degrees)');
  await roll.fill('46');
  await expect(panel.getByRole('alert')).toHaveText('Enter a roll from -45° to 45°.');
  await expect(apply).toBeDisabled();
  await roll.fill('5');
  await expect(panel.getByRole('alert')).toHaveCount(0);
  await apply.click();

  await expect(panel).toHaveCount(0);
  expect(bodies).toEqual([{ shot_number: last, scope: 'session', change: { roll_deg: 5 } }]);
  await expect(page.getByRole('status').filter({ hasText: 'Recalibration applied' })).toContainText(
    'Recalibration applied: 3 shots moved.',
  );
});

test('FR-CAL-014 an excluded shot is not the shot of a recalibration', async ({ page, request }) => {
  const title = `Recalibrate excluded ${randomUUID().slice(0, 8)}`;
  const { id, last } = await endedSession(request, title);
  const excluded = await request.post(`${base}/api/v1/sessions/${id}/exclude-shot`, {
    data: { shot_number: last, excluded: true },
  });
  expect(excluded.ok()).toBe(true);
  await withRawDetections(page, id, null);
  const bodies = await recalibrationResult(page, id, [1]);
  // The excluded shot is the selected one. The station takes the last valid shot.
  const panel = await openPanel(page, title, last);
  await expect(panel.getByLabel('From the last valid shot to the end of the session')).toBeVisible();
  await panel.getByLabel('Change the values').check();
  await panel.getByLabel('Roll (degrees)').fill('5');
  await panel.getByRole('button', { name: 'Apply recalibration' }).click();
  await expect(panel).toHaveCount(0);
  expect(bodies).toEqual([{ scope: 'session', change: { roll_deg: 5 } }]);
});
