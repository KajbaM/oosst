import { Gauge } from 'lucide-react';
import { t } from './i18n';
import SettingsForm from './SettingsForm';

/**
 * Settings → Scoring and metrics (FR-SET-006, docs/13 §7.4): the metric
 * parameters of the station and the analysis parameters of History. Each
 * group is a generic settings form.
 */
export default function ScoringMetricsSettings() {
  return (
    <section className="settings-band" aria-labelledby="scoring-metrics-title">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Gauge size={17} />
        </span>
        <div>
          <span className="eyebrow">{t('settings.scoringMetrics.eyebrow')}</span>
          <h2 id="scoring-metrics-title">{t('settings.scoringMetrics.title')}</h2>
          <p>{t('settings.scoringMetrics.help')}</p>
        </div>
      </div>
      <SettingsForm group="metrics" />
      <SettingsForm group="analysis" />
    </section>
  );
}
