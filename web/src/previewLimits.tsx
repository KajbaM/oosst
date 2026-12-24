import { useEffect, useState } from 'react';
import { t } from './i18n';
import SettingsField from './SettingsField';
import { useShowsAny } from './uiMode';
import { settingField } from './settingFields';
import { boundsAt, defaultAt } from './settingsSchema';
import { numberCodec, useViewSetting } from './viewSettings';

/**
 * The preview limits of this browser (`preview.max_fps`, `preview.max_width`,
 * scope client, apply live; docs/08 §8.2, FR-SET-001). They are view
 * settings `oosst.v1.view.preview.<key>` with the schema defaults and
 * ranges (A3). The preview image sends them as query parameters, so a
 * valid value opens a new stream when its field loses the focus.
 */
const VIEW = 'preview';
type LimitKey = 'max_fps' | 'max_width';

/** The keys of the limit inputs. `SettingsField` sets `data-setting-key` from this list. */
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

/**
 * The limits of a preview stream. A `large` preview (full screen or its own
 * window) shows the width of the camera, unless the user set a width.
 */
export function usePreviewLimits(large = false): PreviewLimits {
  const [max_fps] = useLimit('max_fps');
  const [max_width] = useLimit('max_width');
  const path = 'preview.max_width';
  const widest = large && max_width === defaultAt<number>(path);
  return { max_fps, max_width: widest ? boundsAt(path).max : max_width };
}

/** The query of the MJPEG preview stream for `limits`. */
export function previewQuery(limits: PreviewLimits): string {
  return `?max_fps=${limits.max_fps}&max_width=${limits.max_width}`;
}

function LimitField({ settingKey, label }: { settingKey: LimitKey; label: string }) {
  const path: (typeof PREVIEW_LIMIT_KEYS)[number] = `preview.${settingKey}`;
  const field = settingField(path);
  const { min, max } = boundsAt(path);
  const [stored, store] = useLimit(settingKey);
  const [text, setText] = useState(String(stored));
  useEffect(() => setText(String(stored)), [stored]);
  const valid = (value: string) => {
    const next = Number(value);
    return value.trim() !== '' && Number.isInteger(next) && next >= min && next <= max;
  };
  return (
    <SettingsField
      field={field}
      text={text}
      label={label}
      errors={valid(text) ? [] : [t('preview.limitOutOfRange', { min, max })]}
      onChange={setText}
      onCommit={(value) => {
        if (valid(value)) store(Number(value));
      }}
    />
  );
}

/** The two preview limits of this browser, below a camera preview. */
export function PreviewLimitFields() {
  // FR-UI-008: hidden, not removed, so the hidden fields still count.
  const anyShown = useShowsAny(PREVIEW_LIMIT_KEYS);
  return (
    <div
      className="preview-limits settings-fields"
      role="group"
      aria-label={t('preview.limitsThisBrowser')}
      hidden={!anyShown}
    >
      <LimitField settingKey="max_fps" label={t('preview.maxFps')} />
      <LimitField settingKey="max_width" label={t('preview.maxWidth')} />
    </div>
  );
}
