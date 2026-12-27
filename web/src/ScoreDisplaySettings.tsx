import { Hash } from 'lucide-react';
import { t } from './i18n';
import ScoreModeSwitch from './ScoreModeSwitch';

/** Settings → Scoring and display: the score display of this browser (FR-SCO-010, docs/13 §7.4). */
export default function ScoreDisplaySettings() {
  return (
    <section className="settings-band" aria-labelledby="score-display-title">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Hash size={17} />
        </span>
        <div>
          <h2 id="score-display-title">{t('scoreMode.label')}</h2>
          <p>{t('scoreMode.help')}</p>
        </div>
      </div>
      <ScoreModeSwitch />
    </section>
  );
}
