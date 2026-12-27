import { useEffect, useState } from 'react';
import { ArrowDown, ArrowUp } from 'lucide-react';
import { t } from '../i18n';
import { useViewSetting } from '../viewSettings';
import {
  COACH_PANELS,
  COACH_PRESETS,
  DEFAULT_PRESET,
  LAYOUT_SETTING,
  PRESET_IDS,
  movePanel,
  presetLayout,
  setPanelVisible,
  type PanelId,
  type PresetId,
} from './layout';
import { useCanConnectSensors } from '../sensors/sensorTransports';
import { PANEL_VIEWS, type CoachPanelContext } from './panels';
import ShotDrawer from './ShotDrawer';
import ScoreModeSwitch from '../ScoreModeSwitch';
import './CoachView.css';

const panelTitle = (id: string) => {
  const entry = COACH_PANELS.find((panel) => panel.id === id);
  return entry ? t(entry.title) : id;
};

/**
 * The Coach view at `/coach` (FR-COACH-001, docs/13 §5.2): a grid of the
 * panels of the registry. The layout of this browser is stored in
 * `oosst.v1.view.coach.layout`. The user selects a preset, and shows,
 * hides or moves a panel. Each of these controls changes the stored layout.
 */
export default function CoachView({ context }: { context: CoachPanelContext }) {
  const [layout, setLayout] = useViewSetting(...LAYOUT_SETTING, presetLayout(DEFAULT_PRESET));
  // The selected shot of the shot table, for the notes panel (FR-COACH-005)
  // and the shot drawer (FR-COACH-007).
  const [selectedShot, setSelectedShot] = useState<number | null>(null);
  // A new session has other shots with the same numbers.
  const sessionId = context.snapshot.session_id;
  useEffect(() => setSelectedShot(null), [sessionId]);
  const selection = { shot: selectedShot, onSelect: setSelectedShot };
  // The sensor panel shows only on a station that can connect a sensor (A11).
  const connects = useCanConnectSensors();
  const absent: PanelId[] = connects ? [] : ['sensors'];
  const panels = layout.panels.filter((panel) => !absent.includes(panel.id));
  const last = panels.length - 1;
  return (
    <section className="coach-view" aria-label={t('coach.title')}>
      <div className="coach-toolbar">
        <label>
          {t('coach.preset')}
          <select
            aria-label={t('coach.preset')}
            value={layout.preset}
            onChange={(event) => setLayout(presetLayout(event.target.value as PresetId))}
          >
            {PRESET_IDS.map((id) => (
              <option key={id} value={id}>
                {t(COACH_PRESETS[id].title)}
              </option>
            ))}
          </select>
        </label>
        <ScoreModeSwitch />
        <details className="coach-layout-editor">
          <summary>{t('coach.editLayout')}</summary>
          <ol role="group" aria-label={t('coach.panels')}>
            {panels.map((panel, index) => {
              const name = panelTitle(panel.id);
              return (
                <li key={panel.id}>
                  <label>
                    <input
                      type="checkbox"
                      aria-label={t('coach.show', { panel: name })}
                      checked={panel.visible}
                      onChange={(event) => setLayout(setPanelVisible(layout, panel.id, event.target.checked))}
                    />{' '}
                    {name}
                  </label>
                  <button
                    type="button"
                    className="button button-secondary icon-button"
                    aria-label={t('coach.moveUp', { panel: name })}
                    title={t('coach.moveUp', { panel: name })}
                    disabled={index === 0}
                    onClick={() => setLayout(movePanel(layout, panel.id, -1, absent))}
                  >
                    <ArrowUp size={14} />
                  </button>
                  <button
                    type="button"
                    className="button button-secondary icon-button"
                    aria-label={t('coach.moveDown', { panel: name })}
                    title={t('coach.moveDown', { panel: name })}
                    disabled={index === last}
                    onClick={() => setLayout(movePanel(layout, panel.id, 1, absent))}
                  >
                    <ArrowDown size={14} />
                  </button>
                </li>
              );
            })}
          </ol>
        </details>
      </div>
      <div className="coach-body">
        <div className={`coach-grid preset-${layout.preset}`}>
          {panels
            .filter((panel) => panel.visible)
            .map((panel) => {
              const Panel = PANEL_VIEWS[panel.id];
              return (
                <section
                  key={panel.id}
                  className={`coach-panel span-${panel.span}`}
                  data-panel={panel.id}
                  aria-labelledby={`coach-panel-${panel.id}`}
                >
                  <h2 id={`coach-panel-${panel.id}`} className="coach-panel-title">
                    {panelTitle(panel.id)}
                  </h2>
                  <div className="coach-panel-body">
                    <Panel context={context} selection={selection} />
                  </div>
                </section>
              );
            })}
        </div>
        <ShotDrawer context={context} selection={selection} />
      </div>
    </section>
  );
}
