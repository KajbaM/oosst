import { t } from './i18n';
import { shotLabel } from './shotNumbers';
import { MAX_COMPARE, type OverlayPosition, type OverlayScope } from './traceOverlay';
import type { Shot } from './types';
import type { TraceOverlays } from './useTraceOverlays';

/** The controls and the legend of the trace overlays (FR-REP-004, FR-PAR-004, docs/13 §6.1). */
export default function OverlayControls({ overlay, shots }: { overlay: TraceOverlays; shots: Shot[] }) {
  const { mode, setMode, position, setPosition, scope, setScope, ticked, traces } = overlay;
  return (
    <>
      <div className="overlay-controls" role="group" aria-label={t('overlay.group')}>
        {(['single', 'compare', 'all'] as const).map((item) => (
          <button
            key={item}
            className={`button ${mode === item ? 'button-primary' : 'button-secondary'}`}
            aria-pressed={mode === item}
            onClick={() => setMode(item)}
          >
            {t(`overlay.mode.${item}`)}
          </button>
        ))}
        {mode === 'all' && (
          <label>
            {t('overlay.scope')}
            <select value={scope} onChange={(event) => setScope(event.target.value as OverlayScope)}>
              {(['series', 'phase', 'session'] as const).map((item) => (
                <option key={item} value={item}>
                  {t(`overlay.scope.${item}`)}
                </option>
              ))}
            </select>
          </label>
        )}
        {mode !== 'single' && (
          <label>
            {t('overlay.position')}
            <select value={position} onChange={(event) => setPosition(event.target.value as OverlayPosition)}>
              <option value="shot_point">{t('overlay.position.shotPoint')}</option>
              <option value="absolute">{t('overlay.position.absolute')}</option>
            </select>
          </label>
        )}
        {mode === 'compare' && (
          <span className="overlay-hint">
            {ticked.length >= MAX_COMPARE
              ? t('overlay.limit', { limit: MAX_COMPARE })
              : t('overlay.tickHint', { limit: MAX_COMPARE })}
          </span>
        )}
      </div>
      {traces && (
        <ul className="overlay-legend" aria-label={t('overlay.legend')}>
          {traces.map((trace) => {
            const record = shots.find((item) => item.number === trace.number);
            return (
              <li key={trace.number} data-number={trace.number}>
                <span className="overlay-swatch" style={{ background: trace.color }} />
                {record ? shotLabel(record, false) : trace.number}
              </li>
            );
          })}
        </ul>
      )}
    </>
  );
}
