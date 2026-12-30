import { t } from './i18n';
import type { GradientLegend, TraceRender, TraceState } from './types';

function GradientBar({ gradient }: { gradient: GradientLegend }) {
  const background = `linear-gradient(90deg, ${gradient.stops
    .map((stop) => `${stop.color} ${(stop.offset * 100).toFixed(1)}%`)
    .join(', ')})`;
  return (
    <span
      className="gradient-legend"
      aria-label={t('target.gradientLabel', {
        title: gradient.title,
        max: gradient.max.toFixed(1),
        unit: gradient.unit,
      })}
    >
      <span className="gradient-title">
        {gradient.title} ({gradient.unit})
      </span>
      <span className="gradient-scale">
        <span className="gradient-bar" style={{ background }} />
        {gradient.ticks.map((tick) => (
          <span key={tick.label} className="gradient-tick" style={{ left: `${tick.offset * 100}%` }}>
            {tick.label}
          </span>
        ))}
      </span>
      <span className="gradient-max">
        {t('target.gradientMax', { max: gradient.max.toFixed(gradient.max < 10 ? 1 : 0) })}
      </span>
    </span>
  );
}

/** The colours of the trace, and the state of the trace. */
export default function TraceLegend({
  trace,
  styled,
  recorded,
}: {
  trace: TraceState | null;
  /** The trace with the display settings; it has the shown colours. */
  styled: TraceRender | null;
  recorded: boolean;
}) {
  const shown = styled ?? trace;
  return (
    <div className="legend trace-legend" aria-label={t('target.traceColorLegend')}>
      {shown?.gradient ? (
        <GradientBar gradient={shown.gradient} />
      ) : (
        shown?.legend.map((entry) => (
          <span key={entry.label}>
            <i style={{ backgroundColor: entry.color }} />
            {entry.label}
          </span>
        ))
      )}
      <span className="target-trace-status" role="status" aria-label={t('target.traceState')}>
        {recorded
          ? trace
            ? t('target.recordedTrace')
            : t('target.shotGroup')
          : trace?.phase === 'outside_dwell'
            ? t('target.outsideCanvas', {
                elapsed: (trace.outside_elapsed_us / 1_000_000).toFixed(1),
                required: (trace.outside_required_us / 1_000_000).toFixed(1),
              })
            : trace?.phase === 'waiting_for_exit'
              ? t('target.waitingCanvasExit')
              : trace?.phase === 'waiting_for_return'
                ? t('target.waitingReturn')
                : trace?.finished
                  ? t('target.traceHeld')
                  : t('target.liveTrace')}
      </span>
    </div>
  );
}
