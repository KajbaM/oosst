import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import CameraControls from './CameraControls';
import { typeText } from './testInput';
import type { CameraControl } from './types';

/**
 * FR-SET-002 (change `number-fields`): a typed value goes to the camera one
 * time, when it is complete. FR-CAP-006 (change `late-answers`): a slow
 * camera answers late, and its answer must not replace newer data.
 */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const TINT: CameraControl = {
  id: '7',
  name: 'Tint',
  kind: 'int',
  minimum: -64,
  maximum: 64,
  step: 1,
  default: 0,
  current: 0,
  read_only: false,
  inactive: false,
  grabbed: false,
  menu: null,
  saved_value: null,
  reapply_error: null,
};

describe('FR-SET-002 typed values of a camera control', () => {
  let container: HTMLDivElement;
  let root: Root;
  let writes: unknown[] = [];

  const pause = (ms: number) => act(() => new Promise<void>((done) => setTimeout(done, ms)));

  beforeEach(async () => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    writes = [];
    vi.stubGlobal(
      'fetch',
      vi.fn((_url: string, init?: RequestInit) => {
        if (init?.method !== 'PUT') return Promise.resolve(Response.json([TINT]));
        const { value } = JSON.parse(String(init.body)) as { value: unknown };
        writes.push(value);
        return Promise.resolve(Response.json(value));
      }),
    );
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    act(() => root.render(<CameraControls deviceId="cam" onError={() => undefined} />));
    await pause(20);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  });

  it('fr_set_002_a_slow_typed_negative_value_is_one_write', async () => {
    const input = container.querySelector<HTMLInputElement>('input[type="number"]');
    if (!input) throw new Error('no number field');
    act(() => input.focus());
    for (const text of ['', '-', '-2', '-20']) {
      typeText(input, text);
      await pause(200);
    }
    expect(writes).toEqual([]);
    act(() => input.blur());
    await pause(250);
    expect(writes).toEqual([-20]);
    expect(input.value).toBe('-20');
  });
});

describe('FR-CAP-006 a camera that answers late', () => {
  let container: HTMLDivElement;
  let root: Root;
  /** The requests that wait for an answer, for example `GET /…/a/controls`. */
  let waiting: { key: string; body: unknown; answer: (value: unknown) => void }[] = [];
  let sent: string[] = [];
  let errors: string[] = [];

  const pause = (ms: number) => act(() => new Promise<void>((done) => setTimeout(done, ms)));
  const show = (deviceId: string) =>
    act(() =>
      root.render(<CameraControls deviceId={deviceId} onError={(message) => errors.push(message)} />),
    );
  const control = (name: string, current = 0): CameraControl => ({ ...TINT, name, current });
  async function answer(key: string, value: unknown) {
    const index = waiting.findIndex((item) => item.key === key);
    if (index < 0) throw new Error(`no request ${key}: ${waiting.map((item) => item.key).join()}`);
    const [item] = waiting.splice(index, 1);
    await act(async () => {
      item.answer(value);
      await new Promise((done) => setTimeout(done, 5));
    });
  }
  const names = () => [...container.querySelectorAll('.control-name strong')].map((name) => name.textContent);
  function slider(): HTMLInputElement {
    const input = container.querySelector<HTMLInputElement>('input[type="range"]');
    if (!input) throw new Error('no slider');
    return input;
  }

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    waiting = [];
    sent = [];
    errors = [];
    vi.stubGlobal(
      'fetch',
      vi.fn((url: string, init?: RequestInit) => {
        const key = `${init?.method ?? 'GET'} ${url.replace('/api/v1/devices/cameras/', '')}`;
        const body = init?.body ? (JSON.parse(String(init.body)) as unknown) : null;
        sent.push(body ? `${key} ${JSON.stringify(body)}` : key);
        return new Promise((done, fail) =>
          waiting.push({
            key,
            body,
            answer: (value) => (value instanceof Error ? fail(value) : done(Response.json(value))),
          }),
        );
      }),
    );
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  });

  it('fr_cap_006_another_camera_hides_the_controls_of_the_former_camera', async () => {
    show('a');
    await answer('GET a/controls', [control('Tint of A')]);
    expect(names()).toEqual(['Tint of A']);
    show('b');
    expect(names()).toEqual([]);
    expect(container.textContent).toContain('Loading camera controls...');
    await answer('GET b/controls', [control('Tint of B')]);
    expect(names()).toEqual(['Tint of B']);
  });

  it('fr_cap_006_a_late_list_of_the_former_camera_is_ignored', async () => {
    show('a');
    show('b');
    await answer('GET b/controls', [control('Tint of B')]);
    await answer('GET a/controls', [control('Tint of A')]);
    expect(names()).toEqual(['Tint of B']);
  });

  it('fr_cap_006_a_late_read_error_of_the_former_camera_is_ignored', async () => {
    show('a');
    show('b');
    await answer('GET b/controls', [control('Tint of B')]);
    await answer('GET a/controls', new Error('camera A does not answer'));
    expect(errors).toEqual([]);
  });

  it('fr_cap_006_a_change_goes_to_its_camera_when_the_user_leaves_at_once', async () => {
    show('a');
    await answer('GET a/controls', [control('Tint of A')]);
    act(() => typeText(slider(), '12'));
    show('b');
    await pause(250);
    expect(sent.filter((line) => line.startsWith('PUT'))).toEqual(['PUT a/controls/7 {"value":12}']);
  });

  it('fr_cap_006_a_late_read_back_does_not_move_a_newer_value', async () => {
    show('a');
    await answer('GET a/controls', [control('Tint of A')]);
    act(() => typeText(slider(), '10'));
    await pause(220);
    act(() => typeText(slider(), '20'));
    await answer('PUT a/controls/7', 10);
    expect(slider().value).toBe('20');
    await pause(220);
    await answer('PUT a/controls/7', 20);
    expect(slider().value).toBe('20');
    expect(sent.filter((line) => line.startsWith('PUT'))).toEqual([
      'PUT a/controls/7 {"value":10}',
      'PUT a/controls/7 {"value":20}',
    ]);
  });
});
