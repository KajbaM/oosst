import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type APIRequestContext, type Page } from '@playwright/test';
import { practiceAppSettings } from './appSettings';

// Delete a saved session from History (FR-REP-008, docs/13 §6). The test
// starts its own station with an empty library, so the deletes never touch
// the sessions of other tests. The undo window is 3 s
// (`session.discard_undo_s`), so the test does not wait 10 s.
const port = Number(process.env.OOSST_E2E_PORT ?? '18080') + 500;
const base = `http://127.0.0.1:${port}`;
const target = 'issf_10m_air_pistol';

let station: ChildProcess | null = null;

test.beforeAll(async ({ request }) => {
  const id = randomUUID();
  station = spawn(
    join(process.cwd(), '..', 'target', 'debug', 'oosst-station'),
    ['--no-open', '--port', String(port)],
    {
      env: {
        ...process.env,
        OOSST_PORT: String(port),
        OOSST_HISTORY_PATH: join(tmpdir(), `oosst-e2e-delete-${id}.db`),
        OOSST_SETTINGS_PATH: join(tmpdir(), `oosst-e2e-delete-${id}.json`),
        OOSST_APP_SETTINGS_PATH: practiceAppSettings(join(tmpdir(), `oosst-e2e-delete-${id}-app.json`)),
      },
      stdio: 'ignore',
    },
  );
  await expect
    .poll(async () => (await request.get(`${base}/api/v1/info`).catch(() => null))?.ok() ?? false, {
      timeout: 30_000,
    })
    .toBe(true);
  const patched = await request.patch(`${base}/api/v1/settings/app`, {
    data: { session: { discard_undo_s: 3 } },
  });
  expect(patched.ok()).toBe(true);
});

test.afterAll(() => {
  station?.kill();
  station = null;
});

/** A started simulator session with at least one shot. Returns its id. */
async function startedSession(request: APIRequestContext, title: string) {
  await request.post(`${base}/api/v1/session/action`, { data: { name: 'session.end' } });
  const created = await request.post(`${base}/api/v1/session`, {
    data: { title, target_id: target, input_mode: 'simulator' },
  });
  expect(created.ok()).toBe(true);
  await request.post(`${base}/api/v1/session/action`, { data: { name: 'session.start' } });
  await expect
    .poll(
      async () => {
        await request.post(`${base}/api/v1/session/action`, { data: { name: 'sim.shot' } });
        return ((await (await request.get(`${base}/api/v1/session`)).json()) as { shots: unknown[] }).shots
          .length;
      },
      { timeout: 60_000, intervals: [250] },
    )
    .toBeGreaterThanOrEqual(1);
  return ((await created.json()) as { session_id: string }).session_id;
}

function savedSession(page: Page, title: string) {
  return page
    .getByRole('complementary', { name: 'Saved sessions' })
    .getByRole('button', { name: new RegExp(title) });
}

async function openSession(page: Page, title: string) {
  await savedSession(page, title).click();
  await expect(page.getByRole('heading', { name: title, exact: true })).toBeVisible();
}

test('FR-REP-008 History deletes a saved session with confirmation and undo', async ({ page, request }) => {
  test.setTimeout(120_000);
  const id = await startedSession(request, 'Delete fixture');
  expect((await request.post(`${base}/api/v1/session/action`, { data: { name: 'session.end' } })).ok()).toBe(
    true,
  );
  await startedSession(request, 'Running fixture');

  await page.goto(`${base}/`);
  await page.getByRole('tab', { name: 'History' }).click();
  await openSession(page, 'Delete fixture');

  // Cancel keeps the session.
  await page.getByRole('button', { name: 'Delete session', exact: true }).click();
  const dialog = page.getByRole('form', { name: 'Delete session' });
  await expect(dialog).toContainText('Delete fixture');
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(dialog).toHaveCount(0);
  await expect(savedSession(page, 'Delete fixture')).toHaveCount(1);

  // Delete: the session leaves the list at once and its detail closes.
  await page.getByRole('button', { name: 'Delete session', exact: true }).click();
  await dialog.getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(savedSession(page, 'Delete fixture')).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Delete fixture', exact: true })).toHaveCount(0);
  const toast = page.getByRole('status', { name: 'Session deleted' });
  await expect(toast).toContainText('Delete fixture');

  // Undo brings it back with its shots.
  await toast.getByRole('button', { name: 'Undo delete' }).click();
  await expect(toast).toHaveCount(0);
  await expect(savedSession(page, 'Delete fixture')).toHaveCount(1);
  await openSession(page, 'Delete fixture');
  await expect(page.getByRole('button', { name: 'Replay shot 1', exact: true })).toBeVisible();

  // Delete again and let the undo window expire.
  await page.getByRole('button', { name: 'Delete session', exact: true }).click();
  await dialog.getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(toast).toBeVisible();
  await expect(toast).toHaveCount(0, { timeout: 6_000 });
  await expect
    .poll(async () => (await request.get(`${base}/api/v1/history/sessions/${id}`)).status(), {
      timeout: 5_000,
    })
    .toBe(404);
  await page.getByRole('button', { name: 'Refresh history' }).click();
  await expect(savedSession(page, 'Running fixture')).toHaveCount(1);
  await expect(savedSession(page, 'Delete fixture')).toHaveCount(0);

  // The running session is protected, and the dialog shows the reason.
  await openSession(page, 'Running fixture');
  await page.getByRole('button', { name: 'Delete session', exact: true }).click();
  await dialog.getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(dialog.getByRole('alert')).toContainText('Session is active');
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(savedSession(page, 'Running fixture')).toHaveCount(1);
  await request.post(`${base}/api/v1/session/action`, { data: { name: 'session.end' } });
});

test('FR-HIST-001 an open History page shows the changes of another client', async ({ page, request }) => {
  test.setTimeout(120_000);
  const ids: string[] = [];
  for (const title of ['First shared', 'Second shared']) {
    ids.push(await startedSession(request, title));
    await request.post(`${base}/api/v1/session/action`, { data: { name: 'session.end' } });
  }
  await page.goto(`${base}/`);
  await page.getByRole('tab', { name: 'History' }).click();
  await openSession(page, 'First shared');
  // Another client deletes the open session: the page opens the newest one.
  const path = `${base}/api/v1/history/sessions/${ids[0]}`;
  expect((await request.delete(path)).ok()).toBe(true);
  await expect(savedSession(page, 'First shared')).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Second shared', exact: true })).toBeVisible();
  expect((await request.post(`${path}/restore`, { data: {} })).ok()).toBe(true);
  await expect(savedSession(page, 'First shared')).toHaveCount(1);
  await expect(page.getByRole('heading', { name: 'Second shared', exact: true })).toBeVisible();
});

// Another device starts a session while the dialog is open. The view then
// moves to the running session, and the dialog must not name that session.
test('FR-REP-008 the delete dialog closes when History moves to another session', async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  await startedSession(request, 'Finished fixture');
  await request.post(`${base}/api/v1/session/action`, { data: { name: 'session.end' } });
  await page.goto(`${base}/`);
  await page.getByRole('tab', { name: 'History' }).click();
  await expect(page.getByRole('heading', { name: 'Finished fixture', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Delete session', exact: true }).click();
  const dialog = page.getByRole('form', { name: 'Delete session' });
  await expect(dialog).toContainText('Finished fixture');

  await startedSession(request, 'Next fixture');
  await expect(page.getByRole('heading', { name: 'Next fixture', exact: true })).toBeVisible();
  await expect(dialog).toHaveCount(0);
  await expect(savedSession(page, 'Finished fixture')).toHaveCount(1);
  await request.post(`${base}/api/v1/session/action`, { data: { name: 'session.end' } });
});
