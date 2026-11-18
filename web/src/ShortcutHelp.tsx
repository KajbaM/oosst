import { useEffect, useState } from 'react';
import { X } from 'lucide-react';
import { t, type MessageKey } from './i18n';
import { SHORTCUTS, comboFromEvent, type ShortcutAction, type ShortcutBindings } from './shortcuts';
import './ShortcutHelp.css';

interface Props {
  bindings: ShortcutBindings;
  onBind: (action: ShortcutAction, combo: string | null) => void;
  onReset: () => void;
  onClose: () => void;
  /** The editor captures a key: the global shortcuts must pause. */
  onCapture: (capturing: boolean) => void;
}

const GROUPS = ['Target', 'Replay', 'Session', 'Calibration', 'View'] as const;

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
  useEffect(() => {
    onCapture(capturing !== null);
    if (!capturing) return;
    const listener = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      const combo = comboFromEvent(event);
      if (!combo) return;
      if (combo !== 'Esc') onBind(capturing, combo);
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
      <section className="shortcut-help" role="dialog" aria-modal="true" aria-label="Keyboard shortcuts">
        <header>
          <h2>Keyboard shortcuts</h2>
          <button type="button" className="text-action" onClick={onReset}>
            Reset defaults
          </button>
          <button type="button" className="close-button" aria-label="Close shortcuts" onClick={onClose}>
            <X size={16} />
          </button>
        </header>
        <div className="shortcut-groups">
          {GROUPS.map((group) => (
            <table key={group} className="shortcut-table" aria-label={`${group} shortcuts`}>
              <caption>{group}</caption>
              <tbody>
                {SHORTCUTS.filter((shortcut) => shortcut.group === group).map((shortcut) => (
                  <tr key={shortcut.action} data-action={shortcut.action}>
                    <td>{shortcut.label}</td>
                    <td className="shortcut-keys">
                      {capturing === shortcut.action ? (
                        <em>Press a key…</em>
                      ) : bindings[shortcut.action].length ? (
                        bindings[shortcut.action].map((key) => <kbd key={key}>{key}</kbd>)
                      ) : (
                        <span className="unbound">none</span>
                      )}
                    </td>
                    <td>
                      <button
                        type="button"
                        className="text-action"
                        aria-label={`Change shortcut: ${shortcut.label}`}
                        onClick={() => setCapturing(shortcut.action)}
                      >
                        Change
                      </button>
                      <button
                        type="button"
                        className="text-action"
                        aria-label={`Clear shortcut: ${shortcut.label}`}
                        onClick={() => onBind(shortcut.action, null)}
                      >
                        Clear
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
        <p className="shortcut-note">Key presenters and foot pedals that send these keys work too.</p>
      </section>
    </div>
  );
}
