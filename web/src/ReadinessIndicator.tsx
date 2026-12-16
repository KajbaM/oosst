import { useEffect, useId, useRef, useState } from 'react';
import { CircleDashed, Radio } from 'lucide-react';
import ReadinessChecklist, { READINESS_ICONS } from './ReadinessChecklist';
import './ReadinessIndicator.css';
import { t } from './i18n';
import { DialogFocus } from './keyboard';
import type { Readiness, TopBarIndicator } from './readiness';
import type { SettingsGroup } from './settingsGroups';

/**
 * The readiness indicator of the top bar (FR-PRO-003, docs/13 §3,
 * docs/21 A-RDY-5). When no session runs, it is a button with the worst
 * status, and it opens the checklist as a popover. While a session runs,
 * it shows the input source and opens nothing.
 *
 * The popover keeps the keyboard rules of NFR-USA-003: Enter or Space opens
 * it, it takes the focus, Escape or a click outside closes it, and the
 * focus goes back to the button.
 */
export default function ReadinessIndicator({
  indicator,
  readiness,
  error,
  onOpenSettings,
}: {
  indicator: TopBarIndicator;
  readiness: Readiness | null;
  error: string;
  /** Opens the Settings group that fixes an item; absent without the Settings view. */
  onOpenSettings?: (group: SettingsGroup) => void;
}) {
  const [open, setOpen] = useState(false);
  const buttonRef = useRef<HTMLButtonElement | null>(null);
  const popoverRef = useRef<HTMLDivElement | null>(null);
  const popoverId = useId();
  const shown = open && indicator.kind === 'readiness';

  useEffect(() => {
    if (!shown) return;
    const outside = (event: PointerEvent) => {
      const node = event.target instanceof Node ? event.target : null;
      if (node && (popoverRef.current?.contains(node) || buttonRef.current?.contains(node))) return;
      setOpen(false);
    };
    document.addEventListener('pointerdown', outside);
    return () => document.removeEventListener('pointerdown', outside);
  }, [shown]);

  if (indicator.kind === 'source') {
    return (
      <span className="local-badge" data-readiness-indicator="source">
        <Radio size={14} />
        <span>{indicator.text}</span>
      </span>
    );
  }
  const Icon = indicator.status ? READINESS_ICONS[indicator.status] : CircleDashed;
  const close = () => {
    setOpen(false);
    buttonRef.current?.focus();
  };
  return (
    <div className="readiness-anchor">
      <button
        ref={buttonRef}
        type="button"
        className="readiness-indicator"
        data-readiness-indicator="readiness"
        data-level={indicator.level}
        aria-label={t('readiness.indicator', { status: indicator.text })}
        aria-haspopup="dialog"
        aria-expanded={shown}
        aria-controls={shown ? popoverId : undefined}
        onClick={() => setOpen((value) => !value)}
      >
        <Icon size={14} aria-hidden="true" />
        <span>{indicator.text}</span>
      </button>
      {shown && (
        <div
          ref={popoverRef}
          id={popoverId}
          className="readiness-popover"
          role="dialog"
          aria-label={t('readiness.list')}
        >
          <DialogFocus
            target={popoverRef}
            trap={false}
            onEscape={close}
            returnFocus={() => buttonRef.current}
          />
          <h2 className="readiness-popover-title">{t('readiness.title')}</h2>
          <ReadinessChecklist
            readiness={readiness}
            error={error}
            onOpenSettings={
              onOpenSettings
                ? (group) => {
                    setOpen(false);
                    onOpenSettings(group);
                  }
                : undefined
            }
          />
        </div>
      )}
    </div>
  );
}
