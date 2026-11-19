import { metricDefinitions, useAnalysisPreferences } from './analysisPreferences';
import { t } from './i18n';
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
            checked={settings.show_group_stats}
            onChange={(event) => update({ show_group_stats: event.target.checked })}
          />{' '}
          {t('analysis.groupStatistics')}
        </label>
        <label>
          <input
            type="checkbox"
            checked={settings.show_timing_stats}
            onChange={(event) => update({ show_timing_stats: event.target.checked })}
          />{' '}
          {t('analysis.timingStatistics')}
        </label>
        <label>
          <input
            type="checkbox"
            checked={settings.show_raw_metrics}
            onChange={(event) => update({ show_raw_metrics: event.target.checked })}
          />{' '}
          {t('analysis.rawDiagnosticMetrics')}
        </label>
      </div>
      <fieldset>
        <legend>{t('analysis.visibleShotMetrics')}</legend>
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
              {metric.label} {metric.unit && `(${metric.unit})`}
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
