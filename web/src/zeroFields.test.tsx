import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, useState } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import { initSync } from '../pkg/oosst_wasm';
import CalibrationSettings from './CalibrationSettings';
import TargetTools from './TargetTools';
import { typeText } from './testInput';
import type { CameraCalibration, CameraDevice } from './types';

// These parts have their own tests.
vi.mock('./ThresholdEditor', () => ({ default: () => null }));
vi.mock('./CalibrationProfiles', () => ({ default: () => null }));
vi.mock('./SettingsForm', () => ({ default: () => null }));

/** The fields that apply on the loss of the focus, while an answer is on its way. */

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

let container: HTMLDivElement;
let root: Root;
/** The bodies of the changes, each with its answer. */
let sent: { body: Record<string, unknown>; answer: (value: unknown) => void }[];
/** The answer to a read. */
let stored: unknown;

beforeAll(() => {
  initSync({ module: readFileSync(resolve(import.meta.dirname, '../pkg/oosst_wasm_bg.wasm')) });
});

beforeEach(() => {
  globalThis.IS_REACT_ACT_ENVIRONMENT = true;
  sent = [];
  vi.stubGlobal('fetch', (_url: string, init?: RequestInit) =>
    !init?.method || init.method === 'GET'
      ? Promise.resolve(Response.json(stored))
      : new Promise<Response>((done) =>
          sent.push({
            body: JSON.parse(String(init.body)) as Record<string, unknown>,
            answer: (value) => done(Response.json(value)),
          }),
        ),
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

const field = <T extends HTMLElement = HTMLInputElement>(name: string) => {
  const label = [...container.querySelectorAll('label')].find((item) => item.textContent?.includes(name));
  const control = label?.control ?? null;
  if (!control) throw new Error(`no field ${name}`);
  return control as unknown as T;
};
const leave = (input: HTMLElement) =>
  act(async () => void input.dispatchEvent(new FocusEvent('focusout', { bubbles: true })));

it('fr_cal_012_the_answer_for_zero_x_keeps_the_text_in_zero_y', async () => {
  const zero = (zero_x_mm: number, zero_y_mm: number) =>
    ({
      px_per_nominal_mm: 4,
      image_width: 640,
      image_height: 480,
      zero_x_mm,
      zero_y_mm,
    }) as CameraCalibration;
  function Page() {
    const [calibration, setCalibration] = useState(zero(0, 0));
    return (
      <TargetTools
        device={{ id: 'cam', name: 'cam', available: true } as CameraDevice}
        deviceId="cam"
        targetId="t"
        targets={[]}
        onTarget={() => undefined}
        calibration={calibration}
        revision=""
        threshold={null}
        onThreshold={() => undefined}
        onCalibration={(_, next) => setCalibration(next)}
        onPreview={() => undefined}
        onError={() => undefined}
      />
    );
  }
  await act(async () => root.render(<Page />));
  typeText(field('Zero X'), '3');
  await leave(field('Zero X'));
  typeText(field('Zero Y'), '-2');
  await act(async () => sent[0].answer(zero(3, 0)));
  expect(field('Zero Y').value).toBe('-2');
  await leave(field('Zero Y'));
  expect(sent.at(-1)?.body).toMatchObject({ zero_x_mm: 3, zero_y_mm: -2 });
});

it('fr_cal_002_a_new_rotation_keeps_the_text_of_the_roll', async () => {
  const version = (id: string, rotate: number) => ({
    profile: { id: 'p' },
    version: {
      id,
      created_utc: '',
      reason: '',
      params: { orientation: { rotate, mirror_h: false, mirror_v: false }, roll_deg: 0, zero_mm: [0, 0] },
    },
  });
  stored = version('v1', 0);
  await act(async () =>
    root.render(
      <CalibrationSettings
        targetId="t"
        targets={[]}
        revision={0}
        onOrientation={() => undefined}
        onStored={() => undefined}
      />,
    ),
  );
  const rotate = field<HTMLSelectElement>('Rotat');
  await act(async () => {
    rotate.value = '180';
    rotate.dispatchEvent(new Event('change', { bubbles: true }));
  });
  typeText(field('Roll'), '1.5');
  stored = version('v2', 180);
  await act(async () => sent[0].answer({}));
  expect(rotate.value).toBe('180');
  expect(field('Roll').value).toBe('1.5');
  await leave(field('Roll'));
  expect(sent.at(-1)?.body).toMatchObject({ orientation: { rotate: 180 }, roll_deg: 1.5 });
});
