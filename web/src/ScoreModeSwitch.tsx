import { t } from './i18n';
import { SCORE_MODES, useScoreMode } from './scoreMode';
import './ScoreModeSwitch.css';

/**
 * The switch between decimal and integer scores (FR-SCO-010, docs/13 §1.3).
 * All switches of the browser show the same view setting. The shortcut D
 * changes it in the Live view.
 */
export default function ScoreModeSwitch() {
  const [mode, setMode] = useScoreMode();
  return (
    <div
      className="score-mode-switch"
      role="group"
      aria-label={t('scoreMode.label')}
      data-setting-key="display.score_mode"
    >
      {SCORE_MODES.map((item) => (
        <button
          key={item}
          type="button"
          aria-label={t(`scoreMode.${item}Scores`)}
          aria-pressed={mode === item}
          title={t(`scoreMode.${item}Title`)}
          onClick={() => setMode(item)}
        >
          {t(`scoreMode.${item}`)}
        </button>
      ))}
    </div>
  );
}
