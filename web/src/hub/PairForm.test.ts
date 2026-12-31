import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { HubStation } from './hubModel';
import PairForm from './PairForm';

/** Sets the value of a controlled input the way a user does. */
function type(input: HTMLInputElement, value: string) {
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')?.set?.call(input, value);
  input.dispatchEvent(new Event('input', { bubbles: true }));
}

describe('FR-HUB-003 PIN form of a lane', () => {
  let container: HTMLDivElement;
  let root: Root;
  const fetchMock = vi.fn();
  const onPaired = vi.fn();

  beforeEach(async () => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    fetchMock.mockReset().mockImplementation(async () => new Response('{"paired":true}'));
    onPaired.mockReset();
    vi.stubGlobal('fetch', fetchMock);
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
    const station = { station_id: 's/1', name: 'Range 1' } as HubStation;
    await act(async () => root.render(createElement(PairForm, { station, onPaired })));
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  });

  async function send(pin: string) {
    await act(async () => type(container.querySelector('input')!, pin));
    await act(async () => {
      container
        .querySelector('form')!
        .dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
    });
  }

  it('fr_hub_003_a_text_that_is_not_a_pin_costs_no_attempt', async () => {
    for (const text of ['12a4', '1234567', '<b>']) {
      await send(text);
      expect(container.querySelector('[role="alert"]')?.textContent).toBe('Enter the 6-digit PIN.');
    }
    expect(fetchMock).not.toHaveBeenCalled();
    expect(onPaired).not.toHaveBeenCalled();
  });

  it('fr_hub_003_a_pin_with_spaces_pairs_the_lane', async () => {
    await send('123 456');
    expect(fetchMock).toHaveBeenCalledOnce();
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit];
    expect(url).toBe('/api/v1/hub/stations/s%2F1/pair');
    expect(JSON.parse(String(init.body))).toEqual({ pin: '123456' });
    expect(onPaired).toHaveBeenCalledOnce();
    expect(container.querySelector('[role="alert"]')).toBeNull();
  });
});
