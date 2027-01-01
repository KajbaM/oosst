import { useRef } from 'react';
import { changeSettings } from './api';
import { t } from './i18n';
import { useStateOf } from './useStateOf';

export type ThresholdMode = 'otsu' | 'adaptive' | 'fixed';

/** The threshold of D1. It lives in the station settings document (A3). */
export interface D1Threshold {
  threshold: number;
  threshold_mode: ThresholdMode;
}

/**
 * The stored threshold with the changes of the user since the read of the
 * equipment profile `generation`, and the function that changes it. The
 * station gets a change after `delayMs`; a drag of the slider sends only its
 * last value. After a refusal, the value that the station has shows again.
 */
export function useD1Threshold(
  stored: D1Threshold | null,
  generation: number,
  onError: (text: string) => void,
) {
  /** The changes that the station accepted. */
  const [saved, setSaved] = useStateOf<Partial<D1Threshold>>(generation, {});
  /** The changes that wait for the answer of the station. */
  const [edit, setEdit] = useStateOf<Partial<D1Threshold>>(generation, {});
  const timer = useRef<number | undefined>(undefined);

  function save(patch: Partial<D1Threshold>) {
    void changeSettings('/api/v1/settings/app', {
      method: 'PATCH',
      body: JSON.stringify({ d1: patch }),
    }).then(
      () => {
        setSaved((former) => ({ ...former, ...patch }));
        answered(patch);
        onError('');
      },
      (reason: unknown) => {
        answered(patch);
        onError(reason instanceof Error ? reason.message : t('camera.detectionSettingsCouldNot'));
      },
    );
  }

  /** A newer change of the same value still waits. */
  function answered(patch: Partial<D1Threshold>) {
    const waits = ([key, value]: [string, unknown]) => patch[key as keyof D1Threshold] !== value;
    setEdit((former) => Object.fromEntries(Object.entries(former).filter(waits)));
  }

  function change(patch: Partial<D1Threshold>, delayMs = 0) {
    setEdit((former) => ({ ...former, ...patch }));
    if (delayMs === 0) return save(patch);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => save(patch), delayMs);
  }

  return [stored && { ...stored, ...saved, ...edit }, change] as const;
}
