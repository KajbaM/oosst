import { useEffect, useRef, useState } from 'react';
import { Maximize2, Play, Square } from 'lucide-react';
import { requestJson } from '../api';
import { t } from '../i18n';

/** Time between two jumps of the disc (docs/19 §7). */
const JUMP_MS = 500;

/**
 * The latency test (FR-TOOL-005, docs/19 §7): the glass-to-glass check of
 * the release checklist. The camera looks at this screen; a dark disc
 * jumps between two positions every 500 ms. A 240 fps phone video (or a
 * photodiode) of the screen and of the trace gives the time from the jump
 * to the drawn trace. The panel also shows the latencies that the station
 * and this browser measure.
 */
export default function LatencyTool({
  e2eP50Ms,
  e2eP95Ms,
}: {
  e2eP50Ms: number | null;
  e2eP95Ms: number | null;
}) {
  const [running, setRunning] = useState(false);
  const [right, setRight] = useState(false);
  const [jumps, setJumps] = useState(0);
  const [captureP95, setCaptureP95] = useState<number | null>(null);
  const stage = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(() => {
      setRight((value) => !value);
      setJumps((value) => value + 1);
    }, JUMP_MS);
    return () => window.clearInterval(timer);
  }, [running]);

  useEffect(() => {
    let active = true;
    const load = () =>
      requestJson<{ session?: { aim_latency_ms?: { p95?: number } | null } }>('/api/v1/diagnostics')
        .then((doc) => active && setCaptureP95(doc.session?.aim_latency_ms?.p95 ?? null))
        .catch(() => active && setCaptureP95(null));
    void load();
    const timer = window.setInterval(() => void load(), 1000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, []);

  const ms = (value: number | null) =>
    value == null ? '--' : t('tools.latency.ms', { value: value.toFixed(0) });
  return (
    <section className="tool-panel" aria-label={t('tools.latency.title')}>
      <h2>{t('tools.latency.title')}</h2>
      <ol className="tool-steps">
        <li>{t('tools.latency.step1')}</li>
        <li>{t('tools.latency.step2')}</li>
        <li>{t('tools.latency.step3')}</li>
        <li>{t('tools.latency.step4')}</li>
      </ol>
      <div className="tool-actions">
        <button type="button" className="button button-primary" onClick={() => setRunning((value) => !value)}>
          {running ? <Square size={14} /> : <Play size={14} />}{' '}
          {running ? t('tools.latency.stop') : t('tools.latency.start')}
        </button>
        <button
          type="button"
          className="button button-secondary"
          onClick={() => void stage.current?.requestFullscreen?.().catch(() => undefined)}
        >
          <Maximize2 size={14} /> {t('tools.latency.fullscreen')}
        </button>
      </div>
      <div
        ref={stage}
        className="latency-stage"
        data-position={right ? 'right' : 'left'}
        data-jumps={jumps}
        aria-label={t('tools.latency.stage')}
        role="img"
      >
        <span className="latency-disc" />
      </div>
      <dl className="tool-results">
        <dt>{t('tools.latency.jumps')}</dt>
        <dd data-field="jumps">{jumps}</dd>
        <dt>{t('tools.latency.capture')}</dt>
        <dd data-field="capture">{ms(captureP95)}</dd>
        <dt>{t('tools.latency.browser')}</dt>
        <dd data-field="browser">
          {e2eP95Ms == null
            ? '--'
            : t('tools.latency.browserValue', { p50: (e2eP50Ms ?? 0).toFixed(0), p95: e2eP95Ms.toFixed(0) })}
        </dd>
      </dl>
    </section>
  );
}
