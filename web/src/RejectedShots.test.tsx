// @vitest-environment jsdom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { RejectedShots } from './SessionRuntime';

const event = (id: number, reason: string, accepted = false) => ({
  id,
  accepted,
  reason,
  message: `Message ${id}`,
  promoted: false,
  shot_id: null,
  x_mm: 1,
});

describe('RejectedShots', () => {
  let box: HTMLElement;
  let root: Root;
  beforeEach(() => {
    box = document.body.appendChild(document.createElement('div'));
    root = createRoot(box);
  });
  afterEach(() => {
    act(() => root.unmount());
    box.remove();
  });

  it('fr_live_011 shows the newest rejected shot, and the older ones behind their number', () => {
    const promote = vi.fn();
    const events = [
      event(9, 'phase_closed'),
      event(8, '', true),
      event(7, 'phase_closed'),
      event(6, 'not_aiming'),
    ];
    act(() => root.render(<RejectedShots events={events} onPromote={promote} />));
    const rows = () => [...box.querySelectorAll('li')].map((row) => row.textContent);
    expect(rows()).toHaveLength(1);
    expect(rows()[0]).toContain('Message 9');
    const details = box.querySelector('details')!;
    expect(details.querySelector('summary')!.textContent).toBe('Older (2)');

    act(() => {
      details.open = true;
      details.dispatchEvent(new Event('toggle'));
    });
    expect(rows()).toHaveLength(3);
    act(() => details.querySelectorAll<HTMLButtonElement>('li button')[1].click());
    expect(promote).toHaveBeenCalledWith(6);
  });

  it('fr_live_011 has no list of older shots with one rejected shot, and nothing without one', () => {
    act(() => root.render(<RejectedShots events={[event(1, 'rise')]} />));
    expect(box.querySelectorAll('li')).toHaveLength(1);
    expect(box.querySelector('details')).toBeNull();
    act(() => root.render(<RejectedShots events={[event(1, '', true)]} />));
    expect(box.textContent).toBe('');
  });
});
