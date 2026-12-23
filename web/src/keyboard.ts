import { useEffect, useState, type KeyboardEvent as ReactKeyboardEvent, type RefObject } from 'react';
import { useLatest } from './useLatest';

/**
 * Keyboard helpers of the M9 keyboard pass (NFR-USA-003, docs/13 §1
 * principle 7): the arrow keys of a tab list and the focus of a dialog.
 */

/** The id of the start of the main content, the target of the skip link. */
export const MAIN_CONTENT_ID = 'main-content';

/**
 * The index of the tab that `key` selects in a list of `count` tabs, or
 * null for another key. A horizontal list uses ArrowLeft and ArrowRight, a
 * vertical list ArrowUp and ArrowDown; both use Home and End. The arrows
 * wrap at the ends (WAI-ARIA tabs pattern).
 */
export function tabIndexForKey(count: number, current: number, key: string, vertical = false): number | null {
  if (count === 0) return null;
  const index = Math.max(0, current);
  if (key === (vertical ? 'ArrowDown' : 'ArrowRight')) return (index + 1) % count;
  if (key === (vertical ? 'ArrowUp' : 'ArrowLeft')) return (index + count - 1) % count;
  if (key === 'Home') return 0;
  if (key === 'End') return count - 1;
  return null;
}

/**
 * The `onKeyDown` handler of a `role="tablist"` element: the arrow keys,
 * Home and End select another tab and move the focus to it. Each tab
 * stays in the Tab order (NFR-USA-003: Tab reaches each view tab).
 */
export function tabListKeyDown(event: ReactKeyboardEvent<HTMLElement>): void {
  if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
  const list = event.currentTarget;
  const tabs = Array.from(list.querySelectorAll<HTMLElement>('[role="tab"]')).filter(
    (tab) => tab.closest('[role="tablist"]') === list && !tab.hasAttribute('disabled'),
  );
  const current = tabs.findIndex((tab) => tab === document.activeElement);
  if (current < 0) return;
  const next = tabIndexForKey(
    tabs.length,
    current,
    event.key,
    list.getAttribute('aria-orientation') === 'vertical',
  );
  if (next === null) return;
  event.preventDefault();
  tabs[next].click();
  tabs[next].focus();
}

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), ' +
  'textarea:not([disabled]), summary, [tabindex]:not([tabindex="-1"])';

/** The elements in `root` that Tab can reach, in document order. */
export function focusableIn(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE)).filter((element) => {
    if (element.closest('[hidden], [inert]')) return false;
    // The content of a closed `details` is not shown; its summary is.
    const details = element.closest('details');
    const summary = element.tagName === 'SUMMARY' && element.parentElement === details;
    if (details && !details.hasAttribute('open') && !summary) return false;
    const style = getComputedStyle(element);
    return style.display !== 'none' && style.visibility !== 'hidden';
  });
}

/**
 * The element that gets the focus for a Tab key in a dialog that keeps the
 * focus, or null when the browser can move the focus itself.
 */
export function trapTarget(
  items: readonly HTMLElement[],
  active: Element | null,
  back: boolean,
): HTMLElement | null {
  if (items.length === 0) return null;
  const index = active ? items.indexOf(active as HTMLElement) : -1;
  if (back) return index <= 0 ? items[items.length - 1] : null;
  return index < 0 || index === items.length - 1 ? items[0] : null;
}

export interface DialogFocusOptions {
  /** Escape calls it. Absent: the dialog is a required decision. */
  onEscape?: () => void;
  /** Tab and Shift+Tab stay in the dialog (a modal dialog). Default true. */
  trap?: boolean;
  /** The element that gets the focus back when the opener is gone. */
  returnFocus?: () => HTMLElement | null;
}

/**
 * The focus of a dialog (NFR-USA-003, docs/13 §1 principle 7):
 * - the dialog takes the focus when it opens: the element with
 *   `data-autofocus`, else the first control;
 * - a modal dialog keeps the focus: Tab and Shift+Tab go round in it;
 * - Escape closes it, unless the dialog is a required decision;
 * - when it closes, the focus goes back to the control that had it, or to
 *   `returnFocus`, or to the start of the main content.
 */
export function useDialogFocus(ref: RefObject<HTMLElement | null>, options: DialogFocusOptions = {}): void {
  // The opener is read in the first render, before a child takes the focus.
  const [opener] = useState(() =>
    document.activeElement instanceof HTMLElement ? document.activeElement : null,
  );
  const latest = useLatest(options);
  useEffect(() => {
    const root = ref.current;
    if (!root) return;
    if (!root.contains(document.activeElement)) {
      const first = root.querySelector<HTMLElement>('[data-autofocus]') ?? focusableIn(root)[0];
      if (first) first.focus();
      else {
        if (!root.hasAttribute('tabindex')) root.tabIndex = -1;
        root.focus();
      }
    }
    const returnFocus = () => latest.current.returnFocus?.();
    const keyDown = (event: KeyboardEvent) => {
      if (event.defaultPrevented) return;
      const { onEscape, trap = true } = latest.current;
      if (event.key === 'Escape') {
        if (!onEscape) return;
        event.preventDefault();
        onEscape();
      } else if (event.key === 'Tab' && trap) {
        const target = trapTarget(focusableIn(root), document.activeElement, event.shiftKey);
        if (!target) return;
        event.preventDefault();
        target.focus();
      }
    };
    root.addEventListener('keydown', keyDown);
    return () => {
      root.removeEventListener('keydown', keyDown);
      const active = document.activeElement;
      // A click outside the dialog that moved the focus wins.
      if (active && active !== document.body && !root.contains(active) && active.isConnected) return;
      const back =
        (opener?.isConnected ? opener : null) ?? returnFocus() ?? document.getElementById(MAIN_CONTENT_ID);
      back?.focus();
    };
  }, [ref, opener, latest]);
}

/**
 * `useDialogFocus` as a component, for a dialog that a parent renders: put
 * it next to the dialog element, in the same condition.
 */
export function DialogFocus({
  target,
  ...options
}: DialogFocusOptions & { target: RefObject<HTMLElement | null> }) {
  useDialogFocus(target, options);
  return null;
}
