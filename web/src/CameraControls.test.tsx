import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import CameraControls from './CameraControls';
import { typeText } from './testInput';
import type { CameraControl } from './types';

/**
 * FR-SET-002 (change `number-fields`): a typed value goes to the camera one
 * time, when it is complete.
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
