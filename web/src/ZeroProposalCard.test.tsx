import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { NotificationProvider } from './Notifications';
import ZeroProposalCard, { groupPlace } from './ZeroProposalCard';

const offer = { shot_ids: [1, 2, 3, 4, 5], dx_mm: -3, dy_mm: 1.24, large: false };

describe('FR-CAL-018 zero proposal', () => {
  let host: HTMLDivElement;
  let root: Root;
  beforeEach(() => {
    localStorage.clear();
    host = document.body.appendChild(document.createElement('div'));
    root = createRoot(host);
  });
  afterEach(() => {
    act(() => root.unmount());
    host.remove();
  });
  const show = (proposal = offer, onCommand = vi.fn().mockResolvedValue({ correction: {} })) => {
    act(() =>
      root.render(
        <NotificationProvider>
          <ZeroProposalCard sessionId="s" proposal={proposal} onCommand={onCommand} />
        </NotificationProvider>,
      ),
    );
    return onCommand;
  };
  const button = (name: string) =>
    [...host.querySelectorAll('button')].find((item) => item.textContent?.trim() === name);

  it('fr_cal_018 the text tells where the group is, opposite to the change', () => {
    expect(groupPlace(offer)).toBe('3.0 mm right and 1.2 mm low');
    expect(groupPlace({ ...offer, dx_mm: 2, dy_mm: 0.04 })).toBe('2.0 mm left');
    expect(groupPlace({ ...offer, dx_mm: 0, dy_mm: -4 })).toBe('4.0 mm high');
    expect(groupPlace({ ...offer, dx_mm: 0.01, dy_mm: 0 })).toBeNull();
  });

  it('fr_cal_018 the button sends the shots of the proposal with the scope from now', async () => {
    const onCommand = show();
    expect(host.textContent).toContain('your 5 zeroing shots is 3.0 mm right and 1.2 mm low');
    await act(async () => button('Move the zero')?.click());
    expect(onCommand).toHaveBeenCalledWith('calib.mpi_zero', {
      shot_ids: [1, 2, 3, 4, 5],
      scope: 'from_now',
    });
  });

  it('fr_cal_018 a kept zero closes the card for this group only', () => {
    show();
    act(() => button('Keep the zero')?.click());
    expect(host.querySelector('.zero-proposal')).toBeNull();
    show({ ...offer, shot_ids: [6, 7, 8] });
    expect(host.querySelector('.zero-proposal')).not.toBeNull();
  });

  it('fr_cal_018 a centred group needs no change, and a large change has a warning', () => {
    show({ ...offer, dx_mm: 0, dy_mm: 0 });
    expect(button('Move the zero')).toBeUndefined();
    expect(host.textContent).toContain('The zero is correct');
    show({ ...offer, dx_mm: 40, large: true });
    expect(host.textContent).toContain('The camera mount may have moved');
  });
});
