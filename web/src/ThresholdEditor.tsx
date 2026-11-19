import { useState } from 'react';
import { numericSetting } from './settingsSchema';
import './detectionSettings.css';
import { t } from './i18n';

/** `d1.threshold` range and default from the generated schema (A3). */
const BOUNDS = numericSetting('d1', 'threshold');

function clamp(value: number): number {
  return Math.min(BOUNDS.max, Math.max(BOUNDS.min, Math.round(value)));
}

interface Props {
  value: number;
  onChange: (value: number) => void;
}

/**
 * Fixed dark-threshold editor (docs/08 §4.1 `d1.threshold`): slider,
 * numeric input and reset, like the camera controls. Typing is kept as
 * text and only valid in-range integers are passed on; anything else is
 * clamped (or reverted when empty) on Enter or blur.
 */
export default function ThresholdEditor({ value, onChange }: Props) {
  const [text, setText] = useState<string | null>(null);

  function commit(raw: string) {
    setText(null);
    const parsed = Number(raw);
    if (raw.trim() === '' || !Number.isFinite(parsed)) return;
    const next = clamp(parsed);
    if (next !== value) onChange(next);
  }

  return (
    <span className="range-editor threshold-editor">
      <input
        type="range"
        data-setting-key="d1.threshold"
        aria-label={t('detection.darkThreshold')}
        min={BOUNDS.min}
        max={BOUNDS.max}
        step={1}
        value={value}
        onChange={(event) => {
          setText(null);
          onChange(Number(event.target.value));
        }}
      />
      <input
        className="numeric-control"
        type="number"
        aria-label={t('detection.darkThresholdValue')}
        min={BOUNDS.min}
        max={BOUNDS.max}
        step={1}
        value={text ?? String(value)}
        onChange={(event) => {
          const raw = event.target.value;
          setText(raw);
          const parsed = Number(raw);
          if (raw.trim() !== '' && Number.isInteger(parsed) && parsed >= BOUNDS.min && parsed <= BOUNDS.max) {
            onChange(parsed);
          }
        }}
        onBlur={(event) => commit(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Enter') {
            event.preventDefault();
            commit(event.currentTarget.value);
          } else if (event.key === 'Escape') {
            setText(null);
          }
        }}
      />
      <button
        type="button"
        className="reset-control"
        title={t('detection.resetToDefault', { default: BOUNDS.default })}
        aria-label={t('detection.resetThresholdDefault')}
        disabled={value === BOUNDS.default}
        onClick={() => {
          setText(null);
          onChange(BOUNDS.default);
        }}
      >
        {t('detection.reset')}
      </button>
    </span>
  );
}
