import { randomUUID } from 'node:crypto';
import { expect, test } from '@playwright/test';

interface StoredSession {
  id: string;
  title: string;
  notes: string;
  tags: string[];
  conditions: Record<string, string>;
}

// FR-SES-008: the New session dialog sends the title, notes, tags and
// conditions. The session row stores them. History shows them and finds
// the session by a tag. The test creates and ends sessions, so it runs
// alone in the session-meta project, after the equipment-switch tests.
test('FR-SES-008 metadata from the New session dialog appears in History', async ({ page, request }) => {
  const suffix = randomUUID().slice(0, 8);
  const title = `Metadata ${suffix}`;
  const tag = `tag-${suffix}`;
  await request.post('/api/v1/session/action', { data: { name: 'session.end' } });

  await page.goto('/');
  await page.getByRole('button', { name: 'New session' }).click();
  const dialog = page.getByRole('form', { name: 'New session' });
  await dialog.getByLabel('Session name').fill(title);
  await dialog.getByText('More details').click();
  await dialog.getByLabel('Notes').fill('Calm air, good light');
  await dialog.getByLabel('Tags').fill(`club, ${tag}`);
  await dialog.getByLabel('Conditions').fill('location: Range 2\ntemperature: 18 C');
  await dialog.getByRole('button', { name: 'Simulator' }).click();
  await dialog.getByRole('button', { name: 'Create session' }).click();
  await expect(page.getByText('RUNNING')).toBeVisible();

  const found = (await (await request.get(`/api/v1/sessions?q=${tag}`)).json()) as {
    sessions: StoredSession[];
  };
  expect(found.sessions).toHaveLength(1);
  expect(found.sessions[0]).toMatchObject({
    title,
    notes: 'Calm air, good light',
    tags: ['club', tag],
    conditions: { location: 'Range 2', temperature: '18 C' },
  });
  await page.getByRole('button', { name: 'End session' }).click();
  await expect(page.getByText('ENDED', { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Close summary' }).click();

  // The metadata of the last session does not go into the next session.
  await page.getByRole('button', { name: 'New session' }).click();
  await expect(dialog.getByLabel('Notes')).toHaveValue('');
  await expect(dialog.getByLabel('Tags')).toHaveValue('');
  await expect(dialog.getByLabel('Conditions')).toHaveValue('');
  // A condition line without a name is refused in the dialog.
  await dialog.getByLabel('Conditions').fill('no name here');
  await dialog.getByRole('button', { name: 'Create session' }).click();
  await expect(dialog.getByRole('alert')).toContainText('name: value');
  await dialog.getByRole('button', { name: 'Cancel' }).click();

  await page.getByRole('tab', { name: 'History' }).click();
  await page.getByLabel('Filter sessions').fill(tag);
  const library = page.getByRole('complementary', { name: 'Saved sessions' });
  const entry = library.getByRole('button', { name: new RegExp(title) });
  await expect(entry).toHaveCount(1);
  await expect(library.getByRole('button')).toHaveCount(1);
  await expect(entry).toContainText(tag);
  await entry.click();
  await expect(page.getByRole('heading', { name: title, exact: true })).toBeVisible();
  const details = page.getByRole('list', { name: 'Session details' });
  await expect(details).toContainText('Calm air, good light');
  await expect(details).toContainText(`club, ${tag}`);
  await expect(details).toContainText('location: Range 2');
  await expect(details).toContainText('temperature: 18 C');

  // FR-SES-013: the user corrects the title and the shooter in History.
  const name = `Ana ${suffix}`;
  const added = await request.post('/api/v1/shooters', { data: { name } });
  expect(added.status()).toBe(201);
  const shooter = (await added.json()) as { id: string };
  const heading = page.locator('.history-session-heading');
  await heading.getByRole('button', { name: 'Edit details' }).click();
  const form = page.getByRole('form', { name: 'Edit details' });
  await expect(form.getByLabel('Notes')).toHaveValue('Calm air, good light');
  await form.getByLabel('Session name').fill(`${title} corrected`);
  await form.getByLabel('Shooter').selectOption({ label: name });
  await form.getByRole('button', { name: 'Save details' }).click();
  await expect(form).toBeHidden();
  await expect(page.getByRole('heading', { name: `${title} corrected`, exact: true })).toBeVisible();
  await expect(details).toContainText(name);
  await expect(details).toContainText(`club, ${tag}`);
  await expect(entry).toContainText(name);
  const stored = (await (await request.get(`/api/v1/sessions?shooter_id=${shooter.id}`)).json()) as {
    sessions: StoredSession[];
  };
  expect(stored.sessions.map((session) => session.title)).toEqual([`${title} corrected`]);
});
