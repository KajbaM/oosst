import { useEffect, useRef } from 'react';
import { t } from './i18n';
import { jsonCodec, useViewSetting } from './viewSettings';

/**
 * Configurable keyboard shortcuts (FR-UI-003, docs/13 §5.1). Defaults follow
 * the docs/13 table (SCATT keys where browsers allow); this browser's
 * changes are stored in `oosst.v1.view.ui.shortcuts` as action → keys.
 * Only actions the UI can perform are listed (A11).
 */
export type ShortcutAction =
  | 'replay'
  | 'zoom_ring_1'
  | 'zoom_ring_2'
  | 'zoom_ring_3'
  | 'zoom_ring_4'
  | 'zoom_ring_5'
  | 'zoom_ring_6'
  | 'zoom_ring_7'
  | 'zoom_ring_8'
  | 'zoom_ring_9'
  | 'zoom_ring_10'
  | 'zoom_cycle'
  | 'fit'
  | 'pause_resume'
  | 'shot'
  | 'adjust_last_shot'
  | 'undo'
  | 'next_phase'
  | 'preview'
  | 'calibration_panel'
  | 'nudge_up'
  | 'nudge_down'
  | 'nudge_left'
  | 'nudge_right'
  | 'color_cycle'
  | 'group_toggle'
  | 'scope_toggle'
  | 'score_mode'
  | 'distance_mode'
  | 'new_session'
  | 'open_session'
  | 'step_back'
  | 'step_forward'
  | 'back_100'
  | 'forward_100'
  | 'jump_shot'
  | 'loop_toggle'
  | 'previous_shot'
  | 'next_shot'
  | 'escape'
  | 'fullscreen'
  | 'help';

export interface ShortcutDefinition {
  action: ShortcutAction;
  group: 'Target' | 'Replay' | 'Session' | 'Calibration' | 'View';
  label: string;
  keys: string[];
  /** The view that owns the keys; elsewhere they keep their browser action. */
  view?: 'history';
}

const ring = (score: number, key: string): ShortcutDefinition => ({
  action: `zoom_ring_${score}` as ShortcutAction,
  group: 'Target',
  label: `Zoom to ring ${score}`,
  keys: [key],
});

export const SHORTCUTS: ShortcutDefinition[] = [
  { action: 'replay', group: 'Replay', label: 'Replay the last shot / pause', keys: ['Space'] },
  { action: 'step_back', group: 'Replay', label: 'Step back one sample', keys: [','] },
  { action: 'step_forward', group: 'Replay', label: 'Step forward one sample', keys: ['.'] },
  { action: 'back_100', group: 'Replay', label: 'Back 100 ms', keys: ['['] },
  { action: 'forward_100', group: 'Replay', label: 'Forward 100 ms', keys: [']'] },
  { action: 'jump_shot', group: 'Replay', label: 'Jump to the shot', keys: ['J'] },
  { action: 'loop_toggle', group: 'Replay', label: 'Loop around the shot', keys: ['L'] },
  {
    action: 'previous_shot',
    group: 'Replay',
    label: 'Previous shot (History)',
    keys: ['PageUp'],
    view: 'history',
  },
  { action: 'next_shot', group: 'Replay', label: 'Next shot (History)', keys: ['PageDown'], view: 'history' },
  ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map((score) => ring(score, String(score))),
  ring(10, '0'),
  { action: 'zoom_cycle', group: 'Target', label: 'Cycle zoom modes', keys: ['Z'] },
  { action: 'fit', group: 'Target', label: 'Reset zoom', keys: ['F'] },
  { action: 'color_cycle', group: 'Target', label: 'Cycle colour mode', keys: ['C'] },
  { action: 'group_toggle', group: 'Target', label: 'Toggle group overlay', keys: ['G'] },
  { action: 'scope_toggle', group: 'Target', label: 'Shots: series ↔ session', keys: ['S'] },
  { action: 'pause_resume', group: 'Session', label: 'Pause / resume', keys: ['P'] },
  { action: 'shot', group: 'Session', label: 'Simulated or camera shot', keys: ['Enter'] },
  { action: 'adjust_last_shot', group: 'Session', label: 'Adjust the last shot', keys: ['A'] },
  { action: 'undo', group: 'Session', label: 'Undo the last shot', keys: ['U'] },
  { action: 'next_phase', group: 'Session', label: 'Next phase', keys: ['N'] },
  { action: 'preview', group: 'Session', label: 'Preview mode on / off', keys: ['V'] },
  { action: 'new_session', group: 'Session', label: 'New session', keys: ['Alt+N'] },
  { action: 'open_session', group: 'Session', label: 'Open a session (History)', keys: ['Ctrl+O'] },
  { action: 'calibration_panel', group: 'Calibration', label: 'Calibration nudge pad', keys: ['K'] },
  { action: 'nudge_up', group: 'Calibration', label: 'Nudge zero up', keys: ['Shift+ArrowUp'] },
  { action: 'nudge_down', group: 'Calibration', label: 'Nudge zero down', keys: ['Shift+ArrowDown'] },
  { action: 'nudge_left', group: 'Calibration', label: 'Nudge zero left', keys: ['Shift+ArrowLeft'] },
  { action: 'nudge_right', group: 'Calibration', label: 'Nudge zero right', keys: ['Shift+ArrowRight'] },
  { action: 'score_mode', group: 'View', label: 'Decimal ↔ integer scores', keys: ['D'] },
  { action: 'distance_mode', group: 'View', label: 'Distance mode', keys: ['F2'] },
  { action: 'escape', group: 'View', label: 'Close overlay / reset zoom', keys: ['Esc'] },
  { action: 'fullscreen', group: 'View', label: t('shortcuts.fullscreen'), keys: ['F11'] },
  { action: 'help', group: 'View', label: 'Keyboard shortcuts', keys: ['?'] },
];

export type ShortcutBindings = Record<ShortcutAction, string[]>;

/** The part of `document` that the full-screen toggle uses (Fullscreen API). */
export interface FullscreenDocument {
  fullscreenElement: Element | null;
  documentElement: { requestFullscreen: () => Promise<void> };
  exitFullscreen: () => Promise<void>;
}

/**
 * Toggles full screen for the whole page (FR-UI-003, F11). The promise
 * rejects when the browser refuses the change.
 */
export function toggleFullscreen(target: FullscreenDocument = document): Promise<void> {
  return target.fullscreenElement ? target.exitFullscreen() : target.documentElement.requestFullscreen();
}

const isOverrides = (value: unknown): value is Partial<ShortcutBindings> =>
  typeof value === 'object' &&
  value !== null &&
  !Array.isArray(value) &&
  Object.entries(value).every(
    ([action, keys]) =>
      SHORTCUTS.some((shortcut) => shortcut.action === action) &&
      Array.isArray(keys) &&
      keys.every((key) => typeof key === 'string'),
  );
const overridesCodec = jsonCodec(isOverrides);

export function defaultBindings(): ShortcutBindings {
  return Object.fromEntries(
    SHORTCUTS.map((shortcut) => [shortcut.action, shortcut.keys]),
  ) as ShortcutBindings;
}

export function resolveBindings(overrides: Partial<ShortcutBindings>): ShortcutBindings {
  return { ...defaultBindings(), ...overrides };
}

const NAMED: Record<string, string> = { ' ': 'Space', Escape: 'Esc', Esc: 'Esc' };

/** Normalised key combination of a key event ("Shift+ArrowUp", "Alt+N", "?"). */
export function comboFromEvent(
  event: Pick<KeyboardEvent, 'key' | 'code' | 'ctrlKey' | 'metaKey' | 'altKey' | 'shiftKey'>,
): string | null {
  if (['Shift', 'Control', 'Alt', 'Meta', 'AltGraph', 'CapsLock', 'Dead'].includes(event.key)) return null;
  let key = NAMED[event.key] ?? event.key;
  // Alt+letter can produce another character on some layouts: use the key code.
  if (event.altKey && event.code.startsWith('Key')) key = event.code.slice(3);
  const printable = key.length === 1;
  if (printable) key = key.toUpperCase();
  const letter = /^[A-Z]$/.test(key);
  const parts: string[] = [];
  if (event.ctrlKey || event.metaKey) parts.push('Ctrl');
  if (event.altKey) parts.push('Alt');
  // Shift is part of punctuation characters ("?"), not a separate modifier.
  if (event.shiftKey && (!printable || letter)) parts.push('Shift');
  parts.push(key);
  return parts.join('+');
}

export function actionFor(bindings: ShortcutBindings, combo: string): ShortcutAction | null {
  for (const shortcut of SHORTCUTS) if (bindings[shortcut.action].includes(combo)) return shortcut.action;
  return null;
}

/** Per-client bindings with change and reset. */
export function useShortcutBindings() {
  const [overrides, setOverrides] = useViewSetting<Partial<ShortcutBindings>>(
    'ui',
    'shortcuts',
    overridesCodec,
    {},
  );
  const bindings = resolveBindings(overrides);
  /** Binds `combo` to `action` alone; another action using it loses it. */
  const bind = (action: ShortcutAction, combo: string | null) => {
    const next: Partial<ShortcutBindings> = { ...overrides };
    if (combo) {
      for (const shortcut of SHORTCUTS) {
        const keys = bindings[shortcut.action];
        if (shortcut.action !== action && keys.includes(combo))
          next[shortcut.action] = keys.filter((key) => key !== combo);
      }
    }
    next[action] = combo ? [combo] : [];
    setOverrides(next);
  };
  const reset = () => setOverrides({});
  return { bindings, bind, reset };
}

export const SHORTCUT_EVENT = 'oosst-shortcut';

export function dispatchShortcut(action: ShortcutAction) {
  window.dispatchEvent(new CustomEvent<ShortcutAction>(SHORTCUT_EVENT, { detail: action }));
}

/** Calls `handler` for every dispatched shortcut action. */
export function useShortcutAction(handler: (action: ShortcutAction) => void) {
  const latest = useRef(handler);
  latest.current = handler;
  useEffect(() => {
    const listener = (event: Event) => latest.current((event as CustomEvent<ShortcutAction>).detail);
    window.addEventListener(SHORTCUT_EVENT, listener);
    return () => window.removeEventListener(SHORTCUT_EVENT, listener);
  }, []);
}

function typingTarget(target: EventTarget | null, combo: string): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  const tag = target.tagName;
  if (tag === 'TEXTAREA') return true;
  if (tag === 'INPUT') {
    const type = (target as HTMLInputElement).type;
    // Checkboxes and ranges do not take text: only their own keys stay native.
    if (type === 'checkbox' || type === 'radio') return combo === 'Space';
    if (type === 'range')
      return combo.startsWith('Arrow') || ['Home', 'End', 'PageUp', 'PageDown'].includes(combo);
    return true;
  }
  if (tag === 'SELECT') return !combo.includes('+') && combo !== 'Esc';
  // Space and Enter activate a focused button natively.
  if (tag === 'BUTTON' || tag === 'SUMMARY' || tag === 'A') return combo === 'Space' || combo === 'Enter';
  return false;
}

/**
 * The one global key listener: maps key combinations to actions and
 * dispatches them. Disabled while `paused` (for example while the editor
 * captures a new key). A shortcut of one view acts only while `view` is it.
 */
export function useGlobalShortcuts(bindings: ShortcutBindings, paused: boolean, view?: string) {
  useEffect(() => {
    if (paused) return;
    const listener = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.repeat) return;
      const combo = comboFromEvent(event);
      if (!combo) return;
      const focusedText = typingTarget(event.target, combo);
      if (focusedText && combo !== 'Esc' && !/^F\d+$/.test(combo)) return;
      const action = actionFor(bindings, combo);
      if (!action) return;
      const owner = SHORTCUTS.find((shortcut) => shortcut.action === action)?.view;
      if (owner && owner !== view) return;
      event.preventDefault();
      dispatchShortcut(action);
    };
    window.addEventListener('keydown', listener);
    return () => window.removeEventListener('keydown', listener);
  }, [bindings, paused, view]);
}
