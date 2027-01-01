import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { publishAppSettings, resetAppSettings } from '../appSettings';
import { typeText } from '../testInput';
import NotesPanel from './NotesPanel';
import type { CoachPanelContext, ShotSelection } from './panels';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const note = (id: string, text: string) => ({
  id,
  session_id: 'a',
  shot_id: null,
  shot_number: null,
  t_us: 1,
  text,
  author_role: 'coach',
  client_name: 'tablet',
  created_utc: '',
});

let container: HTMLDivElement;
let root: Root;
/** The commands that wait for the answer of the station. */
let sent: { name: string; args: Record<string, unknown>; answer: () => void }[];

const area = () => container.querySelector('textarea')!;
const edit = () => container.querySelector<HTMLInputElement>('.coach-note-edit input');
const press = (selector: string) =>
  act(async () => container.querySelector<HTMLButtonElement>(selector)!.click());
const write = (text: string) =>
  act(async () => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')!.set!.call(area(), text);
    area().dispatchEvent(new Event('input', { bubbles: true }));
  });

beforeEach(async () => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  const settings = { coach: { quick_tags: [] } };
  vi.stubGlobal('fetch', async () => Response.json({ settings }));
  resetAppSettings();
  publishAppSettings(settings);
  sent = [];
  container = document.createElement('div');
  document.body.append(container);
  root = createRoot(container);
  const context = {
    snapshot: { session_id: 'a', shots: [] },
    notes: [note('1', 'flinch'), note('2', 'late')],
    noteAccess: { add: true, edit: true, delete: true },
    notesError: null,
    onNoteCommand: (name: string, args: Record<string, unknown>) =>
      new Promise<void>((answer) => sent.push({ name, args, answer })),
  } as unknown as CoachPanelContext;
  await act(async () =>
    root.render(<NotesPanel context={context} selection={{ shot: null } as ShotSelection} />),
  );
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  sessionStorage.clear();
  resetAppSettings();
  vi.unstubAllGlobals();
});

it('fr_coach_005_a_text_that_the_user_types_during_the_save_stays', async () => {
  await write('grip');
  await press('.coach-note-form button');
  await write('next note');
  await act(async () => sent[0].answer());
  expect(area().value).toBe('next note');
  await press('.coach-note-form button');
  await act(async () => sent[1].answer());
  expect(sent.map(({ args }) => args.text)).toEqual(['grip', 'next note']);
  expect(area().value).toBe('');
});

it('fr_coach_005_two_presses_of_save_add_one_note', async () => {
  await write('grip');
  await press('.coach-note-form button');
  await press('.coach-note-form button');
  expect(sent).toHaveLength(1);
});

it('fr_coach_005_the_end_of_a_save_does_not_close_the_edit_of_another_note', async () => {
  await press('button[aria-label="Edit note flinch"]');
  typeText(edit()!, 'flinch left');
  await press('.coach-note-edit button[type="submit"]');
  await press('button[aria-label="Edit note late"]');
  typeText(edit()!, 'late shot');
  await act(async () => sent[0].answer());
  expect(edit()?.value).toBe('late shot');
  await press('.coach-note-edit button[type="submit"]');
  await act(async () => sent[1].answer());
  expect(edit()).toBeNull();
});
