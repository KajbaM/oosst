import { useMemo } from 'react';
import {
  CUSTOM_PRESET,
  defaultAnalysisPreferences,
  metricDefinitions,
  metricPresets,
  presetOf,
  shownUnit,
  useAnalysisPreferences,
} from './analysisPreferences';
import { t, type MessageKey } from './i18n';
/** The label of each preset id of the core (FR-MET-011). */
const PRESET_LABELS: Record<string, MessageKey> = {
  default: 'analysis.presetDefault',
  aiming: 'analysis.presetAiming',
  shot_release: 'analysis.presetShotRelease',
  scoring: 'analysis.presetScoring',
  [CUSTOM_PRESET]: 'analysis.presetCustom',
};
/** The label of a preset; the id when the UI has no label for it. */
export function presetLabel(id: string): string {
  const key = PRESET_LABELS[id];
  return key ? t(key) : id;
}
export const graphDefinitions = [
  ['score_time', t('analysis.scoreVsTime')],
  ['distance', t('analysis.distanceCenter')],
  ['speed', t('analysis.speed')],
  ['xy', t('analysis.xYPosition')],
  ['score', t('analysis.aimScore')],
  ['shift', t('analysis.shotTimingShift')],
  ['intervals', t('analysis.shotIntervals')],
] as const;
export default function AnalysisOptions() {
  const [settings, update] = useAnalysisPreferences();
  const presets = useMemo(() => metricPresets(), []);
  const preset = presetOf(settings.visible_metrics, presets);
  const toggle = (values: string[], key: string, enabled: boolean) =>
    enabled ? [...values, key] : values.filter((value) => value !== key);
  return (
    <details className="analysis-options">
      <summary>{t('analysis.metricsGraphs')}</summary>
      <div className="analysis-option-heading">
        <label>
          {t('analysis.controlWindow')}
          <select
            aria-label={t('analysis.controlWindow')}
            value={settings.control_ms}
            onChange={(event) => update({ control_ms: Number(event.target.value) })}
          >
            {[250, 500, 1000, 2000, 3000, 5000].map((value) => (
              <option key={value} value={value}>
                {t('unit.sValue', { value: value / 1000 })}
              </option>
            ))}
          </select>
        </label>
        <label>
          <input
            type="checkbox"
            checked={settings.show_raw_metrics}
            onChange={(event) => update({ show_raw_metrics: event.target.checked })}
          />{' '}
          {t('analysis.rawDiagnosticMetrics')}
        </label>
        <button
          type="button"
          className="button button-secondary"
          onClick={() => update(defaultAnalysisPreferences())}
        >
          {t('analysis.resetToDefault')}
        </button>
      </div>
      <fieldset>
        <legend>{t('analysis.visibleShotMetrics')}</legend>
        <label className="analysis-preset">
          {t('analysis.metricPreset')}
          <select
            aria-label={t('analysis.metricPreset')}
            value={preset}
            onChange={(event) => {
              const chosen = presets.find((item) => item.id === event.target.value);
              if (chosen) update({ visible_metrics: chosen.keys });
            }}
          >
            {presets.map((item) => (
              <option key={item.id} value={item.id}>
                {presetLabel(item.id)}
              </option>
            ))}
            {preset === CUSTOM_PRESET && (
              <option value={CUSTOM_PRESET} disabled>
                {presetLabel(CUSTOM_PRESET)}
              </option>
            )}
          </select>
        </label>
        <div className="analysis-checks">
          {metricDefinitions().map((metric) => (
            <label key={metric.key}>
              <input
                type="checkbox"
                aria-label={t('analysis.show', { label: metric.label })}
                checked={settings.visible_metrics.includes(metric.key)}
                onChange={(event) =>
                  update({
                    visible_metrics: toggle(settings.visible_metrics, metric.key, event.target.checked),
                  })
                }
              />
              {metric.label} {shownUnit(metric.unit) && `(${shownUnit(metric.unit)})`}
            </label>
          ))}
        </div>
      </fieldset>
      <fieldset>
        <legend>{t('analysis.visibleGraphs')}</legend>
        <div className="analysis-checks">
          {graphDefinitions.map(([key, label]) => (
            <label key={key}>
              <input
                type="checkbox"
                aria-label={t('analysis.showGraph', { label })}
                checked={settings.visible_graphs.includes(key)}
                onChange={(event) =>
                  update({ visible_graphs: toggle(settings.visible_graphs, key, event.target.checked) })
                }
              />
              {label}
            </label>
          ))}
        </div>
      </fieldset>
    </details>
  );
}
