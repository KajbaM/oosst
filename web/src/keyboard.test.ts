import { act, createElement, useRef } from 'react';
import { createRoot } from 'react-dom/client';
import { describe, expect, it, vi } from 'vitest';
import { focusableIn, MAIN_CONTENT_ID, tabIndexForKey, trapTarget, useDialogFocus } from './keyboard';
import TargetSwapDialog from './TargetSwapDialog';
import type { Snapshot } from './types';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

function Dialog({ onEscape }: { onEscape?: () => void }) {
  const ref = useRef<HTMLElement | null>(null);
  useDialogFocus(ref, { onEscape });
  return createElement(
    'section',
    // `createElement` in place of JSX: the rule does not know this call.
    // eslint-disable-next-line react-hooks/refs
    { ref },
    createElement('button', { id: 'first' }),
    createElement('button', { id: 'last' }),
  );
}

function escape(target: Element): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
  act(() => {
    target.dispatchEvent(event);
  });
  return event;
}

describe('NFR-USA-003 keyboard helpers', () => {
  it('nfr_usa_003_tab_list_arrows_wrap_and_home_end_jump', () => {
    expect(tabIndexForKey(4, 0, 'ArrowRight')).toBe(1);
    expect(tabIndexForKey(4, 3, 'ArrowRight')).toBe(0);
    expect(tabIndexForKey(4, 0, 'ArrowLeft')).toBe(3);
    expect(tabIndexForKey(4, 2, 'Home')).toBe(0);
    expect(tabIndexForKey(4, 1, 'End')).toBe(3);
    // A horizontal list ignores the vertical arrows, and the reverse.
    expect(tabIndexForKey(4, 1, 'ArrowDown')).toBeNull();
    expect(tabIndexForKey(4, 1, 'ArrowDown', true)).toBe(2);
    expect(tabIndexForKey(4, 1, 'ArrowRight', true)).toBeNull();
    expect(tabIndexForKey(4, 1, 'Enter')).toBeNull();
    expect(tabIndexForKey(0, 0, 'ArrowRight')).toBeNull();
  });

  it('nfr_usa_003_dialog_trap_goes_round_at_the_ends_only', () => {
    document.body.innerHTML = '<button id="a"></button><button id="b"></button><button id="c"></button>';
    const items = Array.from(document.querySelectorAll<HTMLElement>('button'));
    const [a, b, c] = items;
    expect(trapTarget(items, c, false)).toBe(a);
    expect(trapTarget(items, a, true)).toBe(c);
    // In the middle, the browser moves the focus.
    expect(trapTarget(items, b, false)).toBeNull();
    expect(trapTarget(items, b, true)).toBeNull();
    // The focus is outside the dialog: it goes in.
    expect(trapTarget(items, document.body, false)).toBe(a);
    expect(trapTarget(items, document.body, true)).toBe(c);
    expect(trapTarget([], a, false)).toBeNull();
  });

  it('nfr_usa_003_focusable_elements_skip_disabled_hidden_and_closed_details', () => {
    document.body.innerHTML = `
      <section id="root">
        <button id="one"></button>
        <button disabled></button>
        <input type="hidden">
        <div hidden><button></button></div>
        <span tabindex="-1"></span>
        <details><summary id="summary"></summary><input id="inside"></details>
        <details open><summary id="open"></summary><select id="choice"></select></details>
        <a href="#x" id="link"></a>
        <div tabindex="0" id="scroll"></div>
        <button style="display: none"></button>
      </section>`;
    const root = document.getElementById('root') as HTMLElement;
    expect(focusableIn(root).map((element) => element.id)).toEqual([
      'one',
      'summary',
      'open',
      'choice',
      'link',
      'scroll',
    ]);
  });

  it('nfr_usa_003_dialog_takes_the_focus_escape_closes_and_the_opener_gets_it_back', () => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    document.body.innerHTML = `<button id="opener"></button><div id="${MAIN_CONTENT_ID}" tabindex="-1"></div><div id="host"></div>`;
    const opener = document.getElementById('opener') as HTMLElement;
    opener.focus();
    const root = createRoot(document.getElementById('host') as HTMLElement);
    const onEscape = vi.fn();
    act(() => root.render(createElement(Dialog, { onEscape })));
    expect(document.activeElement?.id).toBe('first');
    expect(escape(document.activeElement as Element).defaultPrevented).toBe(true);
    expect(onEscape).toHaveBeenCalledTimes(1);
    act(() => root.render(createElement('p')));
    expect(document.activeElement).toBe(opener);
    // The opener is gone: the focus goes to the start of the main content.
    act(() => root.render(createElement(Dialog, { onEscape })));
    opener.remove();
    act(() => root.render(createElement('p')));
    expect(document.activeElement?.id).toBe(MAIN_CONTENT_ID);
    act(() => root.unmount());
  });

  it('nfr_usa_003_target_change_dialog_is_a_required_decision_without_escape', () => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    document.body.innerHTML = '<div id="host"></div>';
    const root = createRoot(document.getElementById('host') as HTMLElement);
    const snapshot = {
      status: 'paused',
      input_mode: 'simulator',
      shots: [],
      actions: {},
    } as unknown as Snapshot;
    act(() =>
      root.render(
        createElement(TargetSwapDialog, {
          swap: { from: 'a', to: 'b', profile_id: null, scale: true },
          snapshot,
          targetName: 'B',
          canRelock: false,
          onConfirm: () => {},
          onSkip: () => {},
        }),
      ),
    );
    const dialog = document.querySelector('[role="dialog"]') as HTMLElement;
    expect(dialog.contains(document.activeElement)).toBe(true);
    // Escape does nothing: the global Esc shortcut gets it (zoom reset), the dialog stays.
    expect(escape(document.activeElement as Element).defaultPrevented).toBe(false);
    expect(document.querySelector('[role="dialog"]')).not.toBeNull();
    act(() => root.unmount());
  });

  it('nfr_usa_003_fr_mod_008_the_start_focus_of_the_target_change_is_never_skip', () => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    document.body.innerHTML = '<div id="host"></div>';
    const focusOf = (scale: boolean) => {
      const root = createRoot(document.getElementById('host') as HTMLElement);
      // A coach cannot do the scale lock, so the button for it does not show.
      const snapshot = {
        status: 'paused',
        input_mode: 'camera',
        shots: [],
        actions: { skip: true, target_confirm: scale },
      } as unknown as Snapshot;
      const swap = { from: 'a', to: 'b', profile_id: null, scale };
      const props = { swap, snapshot, targetName: 'B', canRelock: false };
      act(() =>
        root.render(createElement(TargetSwapDialog, { ...props, onConfirm: () => {}, onSkip: () => {} })),
      );
      const text = document.activeElement?.textContent;
      act(() => root.unmount());
      return text;
    };
    expect(focusOf(true)).toBe('Confirm');
    expect(focusOf(false)).toBe('Target change');
  });
});
