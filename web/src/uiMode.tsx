import { createContext, useContext, useEffect, useId, useMemo, useState, type ReactNode } from 'react';
import { t } from './i18n';
import { valueAt } from './settingFields';
import { defaultAt, settingAt } from './settingsSchema';
import { enumCodec, useViewSetting } from './viewSettings';
import './uiMode.css';

/**
 * Simple and advanced mode of the UI (FR-UI-008, docs/13 §1). The mode is
 * a view setting of this browser: `oosst.v1.view.ui_mode`, default
 * `simple`. The simple mode hides the settings that the core schema marks
 * `advanced` (`x-oosst-level`, A3) and the technical views. A hidden
 * setting still applies; the station does not know the mode.
 */
export const UI_MODES = ['simple', 'advanced'] as const;
export type UiMode = (typeof UI_MODES)[number];
export const UI_MODE_VIEW = 'ui_mode';
export const DEFAULT_UI_MODE: UiMode = 'simple';
const uiModeCodec = enumCodec(UI_MODES);

/** The mode of this browser as React state; all components follow a change. */
export function useUiMode(): [UiMode, (mode: UiMode) => void] {
  return useViewSetting(UI_MODE_VIEW, '', uiModeCodec, DEFAULT_UI_MODE);
}

/** The level of a settings key from the schema; a key without a level is advanced. */
export function settingLevel(path: string): 'basic' | 'advanced' {
  const node = settingAt(path) as { 'x-oosst-level'?: unknown } | undefined;
  return node?.['x-oosst-level'] === 'basic' ? 'basic' : 'advanced';
}

/** Whether the mode shows the setting `path`. */
export function showsSetting(mode: UiMode, path: string): boolean {
  return mode === 'advanced' || settingLevel(path) === 'basic';
}

/** A JSON text with sorted object keys, so equal values give equal texts. */
function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(',')}]`;
  if (value !== null && typeof value === 'object') {
    const entries = Object.entries(value as Record<string, unknown>).sort(([a], [b]) => (a < b ? -1 : 1));
    return `{${entries.map(([key, item]) => `${JSON.stringify(key)}:${canonical(item)}`).join(',')}}`;
  }
  return JSON.stringify(value ?? null);
}

function schemaDefault(path: string): unknown {
  try {
    return defaultAt<unknown>(path);
  } catch {
    return undefined;
  }
}

/** Whether `value` differs from the schema default of `path`; an unknown value is no change. */
export function differsFromDefault(path: string, value: unknown): boolean {
  return value !== undefined && canonical(value) !== canonical(schemaDefault(path));
}

/**
 * The keys of `paths` that the mode hides and whose value in the settings
 * document is not the default. A `null` document (not loaded) gives none.
 */
export function changedHidden(mode: UiMode, paths: readonly string[], settings: unknown): string[] {
  if (settings === null || settings === undefined) return [];
  return paths.filter(
    (path) => !showsSetting(mode, path) && differsFromDefault(path, valueAt(settings, path)),
  );
}

interface Registry {
  report: (id: string, keys: readonly string[]) => void;
  forget: (id: string) => void;
}

const RegistryContext = createContext<Registry | null>(null);
const CountContext = createContext(0);

/**
 * One group of settings for the count "Advanced settings changed: N". The
 * components in the group report their hidden settings that are not the
 * default; `AdvancedChangedNotice` shows the number of different keys.
 */
export function HiddenSettingsGroup({ children }: { children: ReactNode }) {
  const [reports, setReports] = useState<Readonly<Record<string, readonly string[]>>>({});
  const registry = useMemo<Registry>(
    () => ({
      report: (id, keys) =>
        setReports((previous) =>
          (previous[id] ?? []).join(' ') === keys.join(' ') ? previous : { ...previous, [id]: keys },
        ),
      forget: (id) =>
        setReports((previous) => {
          if (!(id in previous)) return previous;
          const next = { ...previous };
          delete next[id];
          return next;
        }),
    }),
    [],
  );
  const count = new Set(Object.values(reports).flat()).size;
  return (
    <RegistryContext.Provider value={registry}>
      <CountContext.Provider value={count}>{children}</CountContext.Provider>
    </RegistryContext.Provider>
  );
}

/** Reports the hidden keys that are not the default to the nearest `HiddenSettingsGroup`. */
function useReport(changed: readonly string[]): void {
  const registry = useContext(RegistryContext);
  const id = useId();
  const keys = changed.join(' ');
  useEffect(() => {
    registry?.report(id, keys === '' ? [] : keys.split(' '));
  }, [registry, id, keys]);
  useEffect(() => () => registry?.forget(id), [registry, id]);
}

/** Returns whether the mode of this browser shows a settings key. */
export function useShowsSetting(): (path: string) => boolean {
  const [mode] = useUiMode();
  return (path) => showsSetting(mode, path);
}

/**
 * Reports the settings of `paths` that the mode hides and that are not the
 * default, to the nearest `HiddenSettingsGroup`. Returns whether the mode
 * shows a key. `settings` is a settings document, or `null` before it loads.
 */
export function useHiddenSettings(paths: readonly string[], settings: unknown): (path: string) => boolean {
  const [mode] = useUiMode();
  useReport(changedHidden(mode, paths, settings));
  return (path) => showsSetting(mode, path);
}

/**
 * The same for one field with its own default, for example a value in
 * seconds of a key in milliseconds. `undefined` is an unknown value.
 */
export function useHiddenField(field: { path: string; default: unknown }, value: unknown): boolean {
  const [mode] = useUiMode();
  const hidden = !showsSetting(mode, field.path);
  const changed = hidden && value !== undefined && canonical(value) !== canonical(field.default);
  useReport(changed ? [field.path] : []);
  return !hidden;
}

/** Whether the mode shows at least one key of `paths`, for a section of several fields. */
export function useShowsAny(paths: readonly string[]): boolean {
  const [mode] = useUiMode();
  return paths.some((path) => showsSetting(mode, path));
}

/**
 * "Advanced settings changed: N" in the simple mode, with a button that
 * turns on the advanced mode. N = 0 shows nothing (FR-UI-008, A10).
 */
export function AdvancedChangedNotice() {
  const count = useContext(CountContext);
  const [mode, setMode] = useUiMode();
  if (mode !== 'simple' || count === 0) return null;
  return (
    <p className="advanced-changed" role="status" data-testid="advanced-changed">
      <span>{t('uiMode.changed', { count })}</span>
      <button type="button" className="advanced-changed-show" onClick={() => setMode('advanced')}>
        {t('uiMode.showAdvanced')}
      </button>
    </p>
  );
}

/** The mode switch: on is the advanced mode. */
export function UiModeSwitch() {
  const [mode, setMode] = useUiMode();
  return (
    <label className="ui-mode-switch" title={t('uiMode.switchHelp')}>
      <input
        type="checkbox"
        role="switch"
        data-testid="ui-mode-switch"
        checked={mode === 'advanced'}
        onChange={(event) => setMode(event.target.checked ? 'advanced' : 'simple')}
      />
      {t('uiMode.advanced')}
    </label>
  );
}
