import { expect, test, type Page } from '@playwright/test';

/**
 * The Coach view (FR-COACH-001, docs/13 §5.2). The session and the stream
 * are mocked, so these tests never change the shared station session.
 * The layout is a per-client view setting (`oosst.v1.view.coach.layout`).
 */
const shot = (number: number, x_mm: number, y_mm: number, score_tenths: number) => ({
  id: number - 1,
  number,
  display_number: number,
  t_us: number * 2_000_000,
  x_mm,
  y_mm,
  score_int: Math.floor(score_tenths / 10),
  score_tenths,
  inner_ten: false,
  kind: 'match',
  status: 'valid',
});

const snapshot = {
  session_id: 'coach-fixture',
  status: 'running',
  title: 'Coach fixture',
  target_id: 'issf_10m_air_pistol',
  input_mode: 'simulator',
  elapsed_us: 7_000_000,
  shots: [shot(1, 2.5, -1.5, 104), shot(2, -6, 4, 97), shot(3, 0.5, 0.5, 108)],
  actions: { undo: true },
};

const OWNER = ['session.pause', 'session.end', 'shot.undo', 'shot.delete', 'shot.exclude', 'sim.shot'];

async function mockStation(
  page: Page,
  role: 'owner' | 'viewer',
  permissions: string[],
  onSocket: (send: (event: object) => void) => void = () => {},
) {
  await page.route('**/api/v1/session', (route) => route.fulfill({ json: snapshot }));
  await page.route('**/api/v1/history/sessions/**', (route) =>
    route.fulfill({ json: { control_ms: 1000, definitions: [], rows: [] } }),
  );
  await page.routeWebSocket('**/api/v1/ws', (socket) => {
    socket.onMessage((message) => {
      const hello = JSON.parse(String(message)) as { type: string };
      if (hello.type !== 'hello') return;
      socket.send(
        JSON.stringify({
          type: 'welcome',
          data: {
            epoch: 'coach-e2e',
            channels: {},
            role,
            permissions,
            station: { id: null, name: 'Lane C' },
          },
        }),
      );
      socket.send(JSON.stringify({ type: 'state', data: snapshot }));
      onSocket((event) => socket.send(JSON.stringify(event)));
    });
  });
}

const panelOrder = (page: Page) =>
  page
    .locator('.coach-panel')
    .evaluateAll((panels) => panels.map((panel) => (panel as HTMLElement).dataset.panel));

async function openCoach(page: Page) {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/coach');
  await expect(page.getByRole('tab', { name: 'Coach' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.locator('[data-panel="session"]').getByText('Coach fixture')).toBeVisible();
}

test.afterEach(async ({ page }) => {
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await page.goto('about:blank');
});

test('FR-COACH-001 coach layout presets and per-client layout', async ({ page, browser }) => {
  await mockStation(page, 'owner', OWNER);
  await openCoach(page);

  // The first open uses the Tablet preset: no composite panel.
  const preset = page.getByLabel('Layout preset');
  await expect(preset).toHaveValue('tablet');
  expect(await panelOrder(page)).toEqual(['session', 'target', 'shots', 'stats']);
  await expect(page.locator('.coach-grid')).toHaveClass(/preset-tablet/);

  // The panels use the Live view components with the same values.
  const coachRows = await page
    .locator('[data-panel="shots"]')
    .getByRole('table', { name: 'Shot table' })
    .locator('tbody tr')
    .allTextContents();
  expect(coachRows).toHaveLength(3);
  expect(coachRows.join(' ')).toContain('10.8');
  // The unit is below the name of its column, not joined to it (FR-REP-009).
  const units = page.locator('[data-panel="shots"] th .column-unit');
  await expect(units.first()).toHaveCSS('display', 'block');
  await expect(page.locator('[data-panel="target"] canvas.target-canvas')).toBeVisible();
  await expect(
    page.locator('[data-panel="stats"]').getByRole('figure', { name: 'Score trend' }),
  ).toBeVisible();
  await expect(
    page.locator('[data-panel="session"]').getByRole('button', { name: 'Pause session' }),
  ).toBeVisible();
  await page.getByRole('tab', { name: 'Live' }).click();
  await expect(page).toHaveURL(/\/$/);
  const liveRows = page.getByRole('table', { name: 'Shot table' }).locator('tbody tr');
  expect(await liveRows.allTextContents()).toEqual(coachRows);
  await page.getByRole('tab', { name: 'Coach' }).click();
  await expect(page).toHaveURL(/\/coach$/);

  // The Wide preset shows the composite and has three columns.
  await preset.selectOption('wide');
  expect(await panelOrder(page)).toEqual(['session', 'target', 'composite', 'stats', 'shots']);
  await expect(page.locator('.coach-grid')).toHaveClass(/preset-wide/);
  await expect(page.locator('[data-panel="composite"]').getByLabel('Composite scope')).toBeVisible();

  // Hide, show and move panels.
  await page.getByText('Edit layout').click();
  const editor = page.getByRole('group', { name: 'Panels' });
  // This station cannot connect a sensor, so the editor does not offer the panel (FR-SEN-009).
  await expect(editor.getByLabel('Show Sensors')).toHaveCount(0);
  await editor.getByLabel('Show Statistics').uncheck();
  expect(await panelOrder(page)).toEqual(['session', 'target', 'composite', 'shots']);
  await editor.getByRole('button', { name: 'Move Shot table up' }).click();
  await editor.getByRole('button', { name: 'Move Shot table up' }).click();
  await editor.getByRole('button', { name: 'Move Live target down' }).click();
  expect(await panelOrder(page)).toEqual(['session', 'shots', 'target', 'composite']);
  await editor.getByLabel('Show Composite').uncheck();
  await editor.getByLabel('Show Composite').check();
  await expect(editor.getByRole('button', { name: 'Move Session controls up' })).toBeDisabled();

  // A reload keeps the layout of this client.
  await page.reload();
  await expect(page.locator('[data-panel="session"]').getByText('Coach fixture')).toBeVisible();
  await expect(preset).toHaveValue('wide');
  expect(await panelOrder(page)).toEqual(['session', 'shots', 'target', 'composite']);
  const stored = await page.evaluate(() => localStorage.getItem('oosst.v1.view.coach.layout'));
  expect(JSON.parse(stored ?? 'null')).toMatchObject({ preset: 'wide' });

  // A second client keeps its own layout.
  const other = await browser.newContext();
  const second = await other.newPage();
  try {
    await mockStation(second, 'owner', OWNER);
    await openCoach(second);
    await expect(second.getByLabel('Layout preset')).toHaveValue('tablet');
    expect(await panelOrder(second)).toEqual(['session', 'target', 'shots', 'stats']);
    await second.getByText('Edit layout').click();
    await second.getByRole('group', { name: 'Panels' }).getByLabel('Show Live target').uncheck();
    expect(await panelOrder(second)).toEqual(['session', 'shots', 'stats']);
  } finally {
    await second.unrouteAll({ behavior: 'ignoreErrors' });
    await other.close();
  }
  await page.reload();
  await expect(page.locator('[data-panel="session"]').getByText('Coach fixture')).toBeVisible();
  expect(await panelOrder(page)).toEqual(['session', 'shots', 'target', 'composite']);

  // Selecting a preset again gives its layout.
  await preset.selectOption('tablet');
  expect(await panelOrder(page)).toEqual(['session', 'target', 'shots', 'stats']);
});

test('FR-COACH-001 FR-LIVE-005 the session controls show the phase and the timer as the Live view', async ({
  page,
}) => {
  const timer = {
    status: 'running',
    step: 2,
    kind: { phase: 'timed_series' },
    label: 'Precision stage',
    elapsed_us: 20_000_000,
    remaining_us: 125_000_000,
    window: { series_index: 2, cycle: 1, open: false, remaining_us: 16_000_000 },
    shots_left: 15,
    timer_running: false,
  };
  await mockStation(page, 'owner', OWNER, (send) => send({ type: 'timer', data: timer }));
  await openCoach(page);
  const bar = page.locator('[data-panel="session"]').getByRole('timer');
  await expect(bar).toContainText('Precision stage');
  await expect(bar).toContainText('02:05');
  await expect(bar).toContainText('Shots left: 15');
  await expect(bar).toContainText('Window closed · 00:16');
  const coach = await bar.innerText();
  await page.getByRole('tab', { name: 'Live' }).click();
  expect(await page.getByRole('timer').innerText()).toBe(coach);
});

test('FR-COACH-001 the target fills its panel on each screen, without an empty band', async ({ page }) => {
  for (const [width, height] of [
    [390, 844],
    [820, 1180],
    [1366, 768],
  ]) {
    await page.setViewportSize({ width, height });
    await page.goto('/coach');
    const canvas = page.locator('[data-panel="target"] canvas.target-canvas');
    await expect(canvas).toBeVisible();
    // The stage has a padding of 6 px at each side.
    await expect
      .poll(
        async () =>
          (await page.locator('[data-panel="target"] .target-stage').boundingBox())!.height -
          (await canvas.boundingBox())!.height,
        { message: `${width}x${height}` },
      )
      .toBeLessThanOrEqual(20);
  }
});

test('FR-COACH-001 viewer sees the Coach view without session controls', async ({ page }) => {
  await mockStation(page, 'viewer', []);
  await openCoach(page);
  const session = page.locator('[data-panel="session"]');
  await expect(session.getByRole('button')).toHaveCount(0);
  await expect(
    page.locator('[data-panel="shots"]').getByRole('button', { name: /Exclude|Delete/ }),
  ).toHaveCount(0);
  // The layout is a view setting of this client, so a viewer can change it.
  await page.getByLabel('Layout preset').selectOption('wide');
  expect(await panelOrder(page)).toEqual(['session', 'target', 'composite', 'stats', 'shots']);
});

test('FR-COACH-004 live graphs panel shows the ring reference lines', async ({ page }) => {
  let send: (event: object) => void = () => {};
  await mockStation(page, 'owner', OWNER, (socketSend) => (send = socketSend));
  await page.goto('/');
  await page.evaluate(() => localStorage.setItem('oosst.v1.view.live.auto_replay', 'false'));
  await openCoach(page);
  await page.getByText('Edit layout').click();
  await page.getByRole('group', { name: 'Panels' }).getByLabel('Show Live graphs').check();
  const panel = page.locator('[data-panel="graphs"]');
  // The panel draws only while it is on the screen.
  await panel.scrollIntoViewIfNeeded();
  const graphs = panel.getByRole('region', { name: 'Live distance and speed graphs' });
  await expect(graphs).toBeVisible();

  // The 10-ring and 9-ring lines come from the target definition and the
  // projectile: 11.5 / 2 + 4.5 / 2 = 8.0 mm and 27.5 / 2 + 4.5 / 2 = 16.0 mm.
  const references = graphs.getByRole('list', { name: 'Ring reference lines' }).getByRole('listitem');
  await expect(references).toHaveText(['10 ring 8.0 mm', '9 ring 16.0 mm']);
  await expect(references.first()).toHaveAttribute('data-distance-mm', '8');
  await expect(references.last()).toHaveAttribute('data-distance-mm', '16');

  // 1.2 s of aim at (3, 0) mm, 100 Hz, after the last shot of the fixture.
  for (let index = 0; index <= 120; index += 1)
    send({ type: 'aim', seq: index + 1, t_us: 7_000_000 + index * 10_000, data: { x_mm: 3, y_mm: 0 } });
  await expect(graphs).not.toHaveAttribute('data-graph-points', '0');
  await expect(graphs.locator('.live-plot')).toHaveCount(2);

  // A new shot marks the shot time: the graphs show the shot at 0.
  send({
    type: 'shot',
    seq: 1,
    t_us: 8_300_000,
    data: { ...shot(4, 3, 0, 105), t_us: 8_300_000 },
  });
  await expect(graphs).toContainText('LAST SHOT · 0 = SHOT');
});

interface Note {
  id: string;
  session_id: string;
  shot_id: number | null;
  shot_number: number | null;
  t_us: number | null;
  author_role: string;
  client_name: string;
  text: string;
  created_utc: string;
}

/**
 * A mocked station that runs the annotation commands of docs/17 §3.9. It
 * keeps the notes, acknowledges each command and sends each change on the
 * `notes` channel to every connected client.
 */
function notesStation(initial: Note[]) {
  const notes = [...initial];
  const clients = new Set<(event: object) => void>();
  const commands: { name: string; args: Record<string, unknown> }[] = [];
  let seq = 0;
  let next = notes.length + 1;
  const broadcast = (type: string, data: object) => {
    seq += 1;
    for (const send of clients) send({ type, ch: 'notes', seq, t_us: snapshot.elapsed_us, data });
  };
  const run = (name: string, args: Record<string, unknown>, role: string): object => {
    commands.push({ name, args });
    if (name === 'annotation.add') {
      const target = snapshot.shots.find((item) => item.id === args.shot_id);
      const note: Note = {
        id: `note-${next++}`,
        session_id: snapshot.session_id,
        shot_id: target ? target.id + 100 : null,
        shot_number: target?.number ?? null,
        // A note without a shot and without a time gets the session time.
        t_us: typeof args.t_us === 'number' ? args.t_us : target ? null : snapshot.elapsed_us,
        author_role: role === 'owner' ? 'shooter' : role,
        client_name: `${role} client`,
        text: String(args.text),
        created_utc: new Date().toISOString(),
      };
      notes.push(note);
      broadcast('annotation.created', note);
      return note;
    }
    const index = notes.findIndex((note) => note.id === args.id);
    if (name === 'annotation.edit') {
      notes[index] = { ...notes[index], text: String(args.text) };
      broadcast('annotation.updated', notes[index]);
      return notes[index];
    }
    notes.splice(index, 1);
    const deleted = { id: String(args.id), session_id: snapshot.session_id };
    broadcast('annotation.deleted', deleted);
    return deleted;
  };
  const attach = async (page: Page, role: 'owner' | 'coach' | 'viewer', permissions: string[]) => {
    await page.route('**/api/v1/session', (route) => route.fulfill({ json: snapshot }));
    await page.route('**/api/v1/history/sessions/**', (route) =>
      route.fulfill({ json: { control_ms: 1000, definitions: [], rows: [] } }),
    );
    // No changed value of `coach.quick_tags`: the panel uses the schema default.
    await page.route('**/api/v1/settings/app', (route) => route.fulfill({ json: { settings: {} } }));
    await page.route(`**/api/v1/sessions/${snapshot.session_id}/annotations`, (route) =>
      route.fulfill({ json: notes }),
    );
    await page.routeWebSocket('**/api/v1/ws', (socket) => {
      const send = (event: object) => socket.send(JSON.stringify(event));
      socket.onMessage((raw) => {
        const message = JSON.parse(String(raw)) as {
          type: string;
          id?: string;
          data?: { name: string; args: Record<string, unknown> };
        };
        if (message.type === 'hello') {
          send({
            type: 'welcome',
            data: {
              epoch: 'notes-e2e',
              channels: {},
              role,
              permissions,
              station: { id: null, name: 'Lane C' },
            },
          });
          send({ type: 'state', data: snapshot });
          clients.add(send);
        } else if (message.type === 'cmd' && message.data) {
          const result = run(message.data.name, message.data.args, role);
          send({ type: 'ack', id: message.id, data: { ok: true, result } });
        }
      });
      socket.onClose(() => clients.delete(send));
    });
  };
  return { attach, commands };
}

const NOTE_WRITES = ['annotation.add', 'annotation.edit', 'annotation.delete'];

async function showNotes(page: Page) {
  await page.getByText('Edit layout').click();
  await page.getByRole('group', { name: 'Panels' }).getByLabel('Show Notes').check();
  const panel = page.locator('[data-panel="notes"]');
  await expect(panel).toBeVisible();
  return panel;
}

test('FR-COACH-005 quick tag on a shot and a note at the current time', async ({ page, browser }) => {
  const station = notesStation([
    {
      id: 'note-0',
      session_id: snapshot.session_id,
      shot_id: null,
      shot_number: null,
      t_us: 3_000_000,
      author_role: 'coach',
      client_name: 'Tablet',
      text: 'Warm-up done',
      created_utc: '2026-11-18T10:00:00Z',
    },
  ]);
  await station.attach(page, 'owner', [...OWNER, ...NOTE_WRITES]);
  await openCoach(page);
  const notes = await showNotes(page);
  const list = (panel: typeof notes) => panel.getByRole('list', { name: 'Notes' }).getByRole('listitem');

  // The default quick tags come from the settings schema.
  await expect(notes.getByRole('group', { name: 'Quick tags' }).getByRole('button')).toHaveText([
    'flinch',
    'good follow-through',
    'late',
    'breathing',
    'trigger',
  ]);
  // The notes of the session load at the start.
  await expect(list(notes)).toHaveCount(1);
  await expect(list(notes).first()).toContainText('00:03');
  await expect(list(notes).first()).toContainText('Warm-up done');

  // A second client sees each change on the `notes` channel.
  const other = await browser.newContext();
  const second = await other.newPage();
  try {
    await station.attach(second, 'coach', NOTE_WRITES);
    await openCoach(second);
    const secondNotes = await showNotes(second);
    await expect(list(secondNotes)).toHaveCount(1);

    // Select shot 2 in the shot table and press the quick tag "flinch".
    const shotRow = (target: Page) => target.locator('[data-panel="shots"] tbody tr[data-number="2"]');
    await shotRow(page).click();
    await expect(shotRow(page)).toHaveAttribute('aria-selected', 'true');
    await expect(notes.getByText('Selected shot: 2')).toBeVisible();
    await notes.getByRole('button', { name: 'flinch' }).click();
    expect(station.commands.at(-1)).toEqual({ name: 'annotation.add', args: { shot_id: 1, text: 'flinch' } });
    for (const panel of [notes, secondNotes]) {
      await expect(list(panel)).toHaveCount(2);
      await expect(list(panel).last()).toContainText('Shot 2');
      await expect(list(panel).last()).toContainText('flinch');
    }
    // The shot table tooltip shows the notes of the shot.
    await expect(shotRow(second)).toHaveAttribute('title', /flinch/);

    // With no shot selected, a free-text note gets the current session time.
    await notes.getByRole('button', { name: 'Clear the shot selection' }).click();
    await expect(shotRow(page)).toHaveAttribute('aria-selected', 'false');
    await expect(notes.getByText('No shot selected')).toBeVisible();
    await notes.getByLabel('Note text').fill('Breathing too long');
    await notes.getByRole('button', { name: 'Save note' }).click();
    expect(station.commands.at(-1)).toEqual({ name: 'annotation.add', args: { text: 'Breathing too long' } });
    await expect(notes.getByLabel('Note text')).toHaveValue('');
    for (const panel of [notes, secondNotes]) {
      await expect(list(panel)).toHaveCount(3);
      await expect(list(panel).last()).toContainText('00:07');
      await expect(list(panel).last()).toContainText('Breathing too long');
      await expect(list(panel).last()).not.toContainText('Shot');
    }

    // Edit a note on the first client.
    await notes.getByRole('button', { name: 'Edit note flinch' }).click();
    await notes.getByLabel('Edited note text').fill('flinch on release');
    await notes.getByRole('button', { name: 'Save the edited note' }).click();
    expect(station.commands.at(-1)).toEqual({
      name: 'annotation.edit',
      args: { id: 'note-2', text: 'flinch on release' },
    });
    for (const panel of [notes, secondNotes])
      await expect(list(panel).nth(1)).toContainText('flinch on release');
    await expect(shotRow(second)).toHaveAttribute('title', /flinch on release/);

    // Delete a note on the second client.
    await secondNotes.getByRole('button', { name: 'Delete note Breathing too long' }).click();
    expect(station.commands.at(-1)).toEqual({ name: 'annotation.delete', args: { id: 'note-3' } });
    for (const panel of [notes, secondNotes]) {
      await expect(list(panel)).toHaveCount(2);
      await expect(panel).not.toContainText('Breathing too long');
    }

    // The Live view uses the same shot table, with the same tooltip.
    await page.getByRole('tab', { name: 'Live' }).click();
    await expect(
      page.getByRole('table', { name: 'Shot table' }).locator('tbody tr[data-number="2"]'),
    ).toHaveAttribute('title', /flinch on release/);
  } finally {
    await other.close();
  }

  // A viewer sees the notes but has no write controls.
  const viewerContext = await browser.newContext();
  const viewer = await viewerContext.newPage();
  try {
    await station.attach(viewer, 'viewer', []);
    await openCoach(viewer);
    const viewerNotes = await showNotes(viewer);
    await expect(list(viewerNotes)).toHaveCount(2);
    await expect(viewerNotes.getByRole('button')).toHaveCount(0);
    await expect(viewerNotes.getByRole('textbox')).toHaveCount(0);
  } finally {
    await viewerContext.close();
  }
});

test('FR-COACH-006 viewer sees the sound event log without buttons', async ({ page }) => {
  const event = (id: number, accepted: boolean, reason: string | null) => ({
    id,
    t_us: 2_000_000 * (id + 1),
    source: 'audio',
    accepted,
    reason,
    message: reason ?? 'accepted',
    shot_id: accepted ? id : null,
    x_mm: 1,
    y_mm: 1,
    features: { peak_db: -14 },
  });
  const events = [event(0, true, null), event(1, false, 'relative_level'), event(2, false, 'manual_reject')];
  let send: (message: object) => void = () => {};
  await mockStation(page, 'viewer', [], (socketSend) => (send = socketSend));
  await openCoach(page);
  await page.getByText('Edit layout').click();
  await page.getByRole('group', { name: 'Panels' }).getByLabel('Show Sound event log').check();
  const panel = page.locator('[data-panel="sound"]');
  // The waveforms draw only while the panel is on the screen.
  await panel.scrollIntoViewIfNeeded();
  send({ type: 'state', data: { ...snapshot, sound_events: events } });
  send({
    type: 'sound',
    data: {
      ...events[1],
      decision: 'rejected',
      level_dbfs: -30.5,
      envelope: { rate_hz: 500, t0_us: 0, values: [1, 2] },
    },
  });
  const rows = panel.getByRole('table', { name: 'Sound events' }).locator('tbody tr');
  await expect(rows).toHaveCount(3);
  // Newest first, with the reason from the message catalogue.
  await expect(rows.nth(0)).toContainText('Rejected by user');
  await expect(rows.nth(1)).toContainText('Too quiet (neighbour)');
  await expect(rows.nth(1)).toContainText('−30.5 dBFS');
  await expect(rows.nth(1).getByRole('img', { name: 'Waveform of sound event 1' })).toBeVisible();
  await expect(rows.nth(2)).toContainText('Accepted');
  await expect(panel.getByRole('button')).toHaveCount(0);
});

test('FR-COACH-008 viewer sees the calibration panel without controls', async ({ page }) => {
  await mockStation(page, 'viewer', []);
  await openCoach(page);
  await page.getByText('Edit layout').click();
  await page.getByRole('group', { name: 'Panels' }).getByLabel('Show Calibration').check();
  const panel = page.locator('[data-panel="calibration"]');
  await expect(panel).toContainText('Your role cannot change the calibration.');
  await expect(panel.locator('canvas.target-canvas')).toBeVisible();
  // The target view keeps its view buttons (zoom). No control changes the calibration.
  await expect(
    panel.getByRole('button', { name: /Nudge|Set zero|Adjust last shot|MPI zero|Apply/ }),
  ).toHaveCount(0);
  await expect(panel.getByLabel('Calibration scope')).toHaveCount(0);
  await expect(panel.getByLabel('MPI shots')).toHaveCount(0);
  await expect(panel.getByRole('region', { name: 'Calibration nudge pad' })).toHaveCount(0);
});
