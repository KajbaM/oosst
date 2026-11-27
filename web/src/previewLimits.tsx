import { useEffect, useState } from 'react';
import { t } from './i18n';
import { boundsAt, defaultAt } from './settingsSchema';
import { numberCodec, useViewSetting } from './viewSettings';

/**
 * The preview limits of this browser (`preview.max_fps`, `preview.max_width`,
 * scope client, apply live; docs/08 §8.2, FR-SET-001). They are view
 * settings `oosst.v1.view.preview.<key>` with the schema defaults and
 * ranges (A3). The preview image sends them as query parameters, so a
 * change opens a new stream at once.
 */
const VIEW = 'preview';
type LimitKey = 'max_fps' | 'max_width';

/** The keys of the limit inputs. `LimitField` sets `data-setting-key` from this list. */
export const PREVIEW_LIMIT_KEYS = ['preview.max_fps', 'preview.max_width'] as const;

export interface PreviewLimits {
  max_fps: number;
  max_width: number;
}

function useLimit(key: LimitKey): [number, (value: number) => void] {
  const path = `preview.${key}`;
  const { min, max } = boundsAt(path);
  return useViewSetting(VIEW, key, numberCodec(min, max), defaultAt<number>(path));
}

export function usePreviewLimits(): PreviewLimits {
  const [max_fps] = useLimit('max_fps');
  const [max_width] = useLimit('max_width');
  return { max_fps, max_width };
}

/** The query of the MJPEG preview stream for `limits`. */
export function previewQuery(limits: PreviewLimits): string {
  return `?max_fps=${limits.max_fps}&max_width=${limits.max_width}`;
}

function LimitField({ settingKey, label }: { settingKey: LimitKey; label: string }) {
  const path: (typeof PREVIEW_LIMIT_KEYS)[number] = `preview.${settingKey}`;
  const { min, max } = boundsAt(path);
  const [stored, store] = useLimit(settingKey);
  const [text, setText] = useState(String(stored));
  useEffect(() => setText(String(stored)), [stored]);
  const value = Number(text);
  const valid = text.trim() !== '' && Number.isInteger(value) && value >= min && value <= max;
  const id = `preview-limit-${settingKey}`;
  return (
    <div className="preview-limit-field">
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        type="number"
        min={min}
        max={max}
        step={1}
        value={text}
        aria-invalid={valid ? undefined : true}
        data-setting-key={path}
        onChange={(event) => {
          setText(event.target.value);
          const next = Number(event.target.value);
          if (event.target.value.trim() !== '' && Number.isInteger(next) && next >= min && next <= max)
            store(next);
        }}
      />
      <small>
        {valid ? t('preview.limitRange', { min, max }) : t('preview.limitOutOfRange', { min, max })}
      </small>
    </div>
  );
}

/** The two preview limits of this browser, below a camera preview. */
export function PreviewLimitFields() {
  return (
    <div className="preview-limits" role="group" aria-label={t('preview.limitsThisBrowser')}>
      <LimitField settingKey="max_fps" label={t('preview.maxFps')} />
      <LimitField settingKey="max_width" label={t('preview.maxWidth')} />
    </div>
  );
}
