import { useCallback, useEffect, useRef, useState } from 'react';
import { AlertTriangle, RefreshCw, SlidersHorizontal } from 'lucide-react';
import { requestJson } from './api';
import type { CameraControl } from './types';
import './CameraControls.css';
import { EquipmentNote } from './EquipmentProfiles';
import { t } from './i18n';
import { useUiMode } from './uiMode';

/**
 * The camera controls panel, generated from the device's control list
 * (FR-CAP-005, FR-CAP-006, docs/13 §7.1). Every V4L2 type has a widget:
 * int (slider, number, reset and range labels), bool (toggle), menu and
 * int menu (select), button (action), bitmask (one box per bit). A
 * disabled control shows why. Each change is debounced per control, then
 * read back; a different read-back value shows an amber mark.
 */
type ControlValue = number | boolean | null;

const DEBOUNCE_MS = 180;

/** Kinds whose change can change the flags of other controls. */
const RELOAD_KINDS = new Set(['bool', 'menu', 'int_menu', 'button']);

function bits(maximum: number): number[] {
  const list: number[] = [];
  for (let bit = 0; bit < 31; bit += 1) {
    if (maximum & (1 << bit)) list.push(bit);
  }
  return list;
}

function display(value: ControlValue | string | undefined): string {
  if (value === true) return 'on';
  if (value === false) return 'off';
  if (value === null || value === undefined) return '–';
  return String(value);
}

export default function CameraControls({
  deviceId,
  onError,
}: {
  deviceId: string;
  onError: (message: string) => void;
}) {
  const [controls, setControls] = useState<CameraControl[]>([]);
  const [loading, setLoading] = useState(false);
  /** Read-back values that differ from the request, by control id. */
  const [mismatch, setMismatch] = useState<Record<string, string>>({});
  // FR-UI-008: the simple mode hides the driver details (type, id, range).
  const [uiMode] = useUiMode();
  const details = uiMode === 'advanced';
  const timers = useRef(new Map<string, number>());
  const encodedId = encodeURIComponent(deviceId);

  const reload = useCallback(async () => {
    setLoading(true);
    try {
      setControls(await requestJson<CameraControl[]>(`/api/v1/devices/cameras/${encodedId}/controls`));
    } catch (reason) {
      onError(reason instanceof Error ? reason.message : t('camera.couldNotReadControls'));
    } finally {
      setLoading(false);
    }
  }, [encodedId, onError]);

  useEffect(() => {
    setMismatch({});
    void reload();
    const pending = timers.current;
    return () => {
      for (const timer of pending.values()) window.clearTimeout(timer);
      pending.clear();
    };
  }, [reload]);

  async function apply(control: CameraControl, value: ControlValue) {
    try {
      const readBack = await requestJson<ControlValue>(
        `/api/v1/devices/cameras/${encodedId}/controls/${control.id}`,
        { method: 'PUT', body: JSON.stringify({ value }) },
      );
      setMismatch((current) => {
        const next = { ...current };
        if (control.kind !== 'button' && readBack !== value) {
          next[control.id] = t('camera.cameraKeptInstead', {
            actual: display(readBack),
            requested: display(value),
          });
        } else {
          delete next[control.id];
        }
        return next;
      });
      if (RELOAD_KINDS.has(control.kind)) {
        await reload();
      } else {
        setControls((current) =>
          current.map((item) => (item.id === control.id ? { ...item, current: readBack } : item)),
        );
      }
    } catch (reason) {
      onError(reason instanceof Error ? reason.message : t('camera.cameraDidNotApply'));
      await reload();
    }
  }

  function change(control: CameraControl, value: ControlValue) {
    if (control.kind !== 'button') {
      setControls((current) =>
        current.map((item) => (item.id === control.id ? { ...item, current: value } : item)),
      );
    }
    const previous = timers.current.get(control.id);
    if (previous !== undefined) window.clearTimeout(previous);
    const timer = window.setTimeout(() => {
      timers.current.delete(control.id);
      void apply(control, value);
    }, DEBOUNCE_MS);
    timers.current.set(control.id, timer);
  }

  function editor(control: CameraControl, disabled: boolean) {
    const numeric = typeof control.current === 'number' ? control.current : control.default;
    switch (control.kind) {
      case 'bool':
        return (
          <label className="toggle-control">
            <input
              type="checkbox"
              aria-label={control.name}
              checked={control.current === true}
              disabled={disabled}
              onChange={(event) => change(control, event.target.checked)}
            />
            <span>{control.current === true ? t('camera.on') : t('camera.off')}</span>
          </label>
        );
      case 'menu':
      case 'int_menu':
        return (
          <select
            aria-label={control.name}
            value={String(numeric)}
            disabled={disabled}
            onChange={(event) => change(control, Number(event.target.value))}
          >
            {(control.menu ?? []).map((item) => {
              const [value, ...label] = item.split(':');
              return (
                <option key={value} value={value.trim()}>
                  {label.join(':').trim()}
                </option>
              );
            })}
          </select>
        );
      case 'button':
        return (
          <button
            type="button"
            className="button button-secondary control-button"
            disabled={disabled}
            onClick={() => change(control, null)}
          >
            {control.name}
          </button>
        );
      case 'bitmask':
        return (
          <div className="bitmask-control" role="group" aria-label={control.name}>
            {bits(control.maximum).map((bit) => (
              <label key={bit}>
                <input
                  type="checkbox"
                  aria-label={t('camera.bit', { name: control.name, bit })}
                  checked={(numeric & (1 << bit)) !== 0}
                  disabled={disabled}
                  onChange={(event) =>
                    change(control, event.target.checked ? numeric | (1 << bit) : numeric & ~(1 << bit))
                  }
                />
                {bit}
              </label>
            ))}
          </div>
        );
      case 'int':
        return (
          <div className="range-editor">
            <input
              type="range"
              aria-label={t('camera.slider', { name: control.name })}
              min={control.minimum}
              max={control.maximum}
              step={Math.max(control.step, 1)}
              value={numeric}
              disabled={disabled}
              onChange={(event) => change(control, Number(event.target.value))}
            />
            <input
              className="numeric-control"
              type="number"
              aria-label={control.name}
              min={control.minimum}
              max={control.maximum}
              step={Math.max(control.step, 1)}
              value={numeric}
              disabled={disabled}
              onChange={(event) => change(control, Number(event.target.value))}
            />
            <button
              className="reset-control"
              title={t('camera.resetToDefault', { default: control.default })}
              aria-label={t('camera.resetName', { name: control.name })}
              disabled={disabled}
              onClick={() => change(control, control.default)}
            >
              {t('camera.reset')}
            </button>
          </div>
        );
      default:
        return <span className="unsupported-control">{t('camera.notEditableDriver')}</span>;
    }
  }

  function rangeText(control: CameraControl): string {
    if (control.kind === 'int') {
      return t('camera.defaultCurrent', {
        minimum: control.minimum,
        maximum: control.maximum,
        default: control.default,
        display: display(control.current),
      });
    }
    if (control.kind === 'bitmask')
      return t('camera.maskCurrent', { maximum: control.maximum, display: display(control.current) });
    return '';
  }

  return (
    <section className="settings-band">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <SlidersHorizontal size={17} />
        </span>
        <div>
          <h2>{t('camera.cameraControls')}</h2>
          <EquipmentNote />
        </div>
        <span className="settings-count">{t('camera.controlCount', { count: controls.length })}</span>
        <button className="button button-secondary" onClick={() => void reload()} disabled={loading}>
          <RefreshCw size={14} className={loading ? 'spinning' : ''} /> {t('camera.reReadDevice')}
        </button>
      </div>
      {controls.length === 0 ? (
        <div className="settings-empty">{t('camera.cameraExposesNoAdjustable')}</div>
      ) : (
        <div className="controls-list">
          {controls.map((control) => {
            const reason = control.disabled_reason ?? null;
            const disabled =
              control.read_only || control.inactive || control.grabbed || control.kind === 'unsupported';
            return (
              <div className="control-row" key={control.id} data-control-kind={control.kind}>
                <div className="control-name">
                  <strong>{control.name}</strong>
                  {details && (
                    <span className="control-kind">
                      {control.kind.replace('_', ' ').toUpperCase()} · {control.id}
                    </span>
                  )}
                  {reason && <span className="control-reason">{reason}</span>}
                  {control.reapply_error && (
                    <span className="control-error">
                      {t('camera.savedValueNotApplied', { reapply_error: control.reapply_error })}
                    </span>
                  )}
                </div>
                <div className="control-editor">
                  {editor(control, disabled)}
                  {mismatch[control.id] && (
                    <span className="control-mismatch" role="status" title={mismatch[control.id]}>
                      <AlertTriangle size={13} /> {mismatch[control.id]}
                    </span>
                  )}
                </div>
                {details && <div className="control-range">{rangeText(control)}</div>}
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
