import { useEffect, useRef, useState } from 'react';
import { X } from 'lucide-react';
import { t, type MessageKey } from './i18n';
import { useDialogFocus } from './keyboard';
import {
  SHORTCUTS,
  comboFromEvent,
  type ShortcutAction,
  type ShortcutBindings,
  type ShortcutDefinition,
} from './shortcuts';
import './ShortcutHelp.css';

interface Props {
  bindings: ShortcutBindings;
  onBind: (action: ShortcutAction, combo: string | null) => void;
  onReset: () => void;
  onClose: () => void;
  /** The editor captures a key: the global shortcuts must pause. */
  onCapture: (capturing: boolean) => void;
}

/** The heading message of each shortcut group, in display order. */
const GROUP_TITLES = {
  Target: 'shortcuts.target',
  Replay: 'shortcuts.replay',
  Session: 'shortcuts.session',
  Calibration: 'shortcuts.calibration',
  View: 'shortcuts.view',
} as const satisfies Record<ShortcutDefinition['group'], MessageKey>;
const GROUPS = Object.keys(GROUP_TITLES) as (keyof typeof GROUP_TITLES)[];

/** Target gestures (docs/13 §5.1, FR-PAR-003, FR-UI-007). They are not configurable. */
const GESTURES: [MessageKey, MessageKey][] = [
  ['gestures.wheel', 'gestures.wheelAction'],
  ['gestures.drag', 'gestures.dragAction'],
  ['gestures.rubberBand', 'gestures.rubberBandAction'],
  ['gestures.doubleClick', 'gestures.doubleClickAction'],
  ['gestures.pinch', 'gestures.pinchAction'],
  ['gestures.doubleTap', 'gestures.doubleTapAction'],
];

/**
 * Keyboard shortcut help and editor (FR-UI-003, `?`). Changes apply to
 * this browser only (`oosst.v1.view.ui.shortcuts`).
 */
export default function ShortcutHelp({ bindings, onBind, onReset, onClose, onCapture }: Props) {
  const [capturing, setCapturing] = useState<ShortcutAction | null>(null);
  const dialog = useRef<HTMLElement | null>(null);
  // NFR-USA-003: the dialog takes and keeps the focus; Escape closes it.
  useDialogFocus(dialog, { onEscape: onClose });
  useEffect(() => {
    onCapture(capturing !== null);
    if (!capturing) return;
    // The listener takes one key only. React removes it with the next
    // effect, after the paint; a key in that time (for example Escape to
    // close the dialog) must reach the global shortcuts.
    let done = false;
    const listener = (event: KeyboardEvent) => {
      if (done) return;
      event.preventDefault();
      event.stopPropagation();
      const combo = comboFromEvent(event);
      if (!combo) return;
      done = true;
      if (combo !== 'Esc') onBind(capturing, combo);
      onCapture(false);
      setCapturing(null);
    };
    window.addEventListener('keydown', listener, true);
    return () => window.removeEventListener('keydown', listener, true);
  }, [capturing, onBind, onCapture]);
  useEffect(() => () => onCapture(false), [onCapture]);
  return (
    <div
      className="dialog-backdrop"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <section
        ref={dialog}
        className="shortcut-help"
        role="dialog"
        aria-modal="true"
        aria-label={t('shortcuts.keyboardShortcuts')}
      >
        <header>
          <h2>{t('shortcuts.keyboardShortcuts')}</h2>
          <button type="button" className="text-action" onClick={onReset}>
            {t('shortcuts.resetDefaults')}
          </button>
          <button
            type="button"
            className="close-button"
            aria-label={t('shortcuts.closeShortcuts')}
            onClick={onClose}
          >
            <X size={16} />
          </button>
        </header>
        <div className="shortcut-groups">
          {GROUPS.map((group) => (
            <table
              key={group}
              className="shortcut-table"
              aria-label={t('shortcuts.groupLabel', { group: t(GROUP_TITLES[group]) })}
            >
              <caption>{t(GROUP_TITLES[group])}</caption>
              <tbody>
                {SHORTCUTS.filter((shortcut) => shortcut.group === group).map((shortcut) => (
                  <tr key={shortcut.action} data-action={shortcut.action}>
                    <td>{shortcut.label}</td>
                    <td className="shortcut-keys">
                      {capturing === shortcut.action ? (
                        <em>{t('shortcuts.pressKey')}</em>
                      ) : bindings[shortcut.action].length ? (
                        bindings[shortcut.action].map((key) => <kbd key={key}>{key}</kbd>)
                      ) : (
                        <span className="unbound">{t('shortcuts.none')}</span>
                      )}
                    </td>
                    <td>
                      <button
                        type="button"
                        className="text-action"
                        aria-label={t('shortcuts.changeShortcut', { label: shortcut.label })}
                        onClick={() => setCapturing(shortcut.action)}
                      >
                        {t('shortcuts.change')}
                      </button>
                      <button
                        type="button"
                        className="text-action"
                        aria-label={t('shortcuts.clearShortcut', { label: shortcut.label })}
                        onClick={() => onBind(shortcut.action, null)}
                      >
                        {t('shortcuts.clear')}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          ))}
          <table className="shortcut-table" aria-label={t('gestures.title')}>
            <caption>{t('gestures.title')}</caption>
            <tbody>
              {GESTURES.map(([gesture, action]) => (
                <tr key={gesture}>
                  <td>{t(action)}</td>
                  <td className="shortcut-keys">
                    <kbd>{t(gesture)}</kbd>
                  </td>
                  <td />
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="shortcut-note">{t('shortcuts.keyPresentersFootPedals')}</p>
      </section>
    </div>
  );
}
