import { useEffect, useState } from 'react';
import { X } from 'lucide-react';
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
        </div>
        <p className="shortcut-note">Key presenters and foot pedals that send these keys work too.</p>
      </section>
    </div>
  );
}
