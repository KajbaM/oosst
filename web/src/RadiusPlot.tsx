import { useCanvasRevision } from './canvasRestore';
import { useEffect, useRef, useState } from 'react';
import { requestJson } from './api';
import { t } from './i18n';
import { drawRadius, type RadiusHistory } from './radiusRenderer';

const POLL_MS = 250;
const PLOT_HEIGHT = 90;

/**
 * The disc radius of the last 10 s (FR-DET-014, docs/13 §7.3). The page
 * reads it only while the camera runs and the graph is on the screen.
 */
export default function RadiusPlot({ deviceId }: { deviceId: string }) {
  const host = useRef<HTMLElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const revision = useCanvasRevision();
  const [visible, setVisible] = useState(false);
  const [history, setHistory] = useState<RadiusHistory | null>(null);

  useEffect(() => {
    const element = host.current;
    if (!element) return;
    const observer = new IntersectionObserver((entries) =>
      setVisible(entries.some((entry) => entry.isIntersecting)),
    );
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    if (!visible) return;
    let active = true;
    let timer: number | undefined;
    async function poll() {
      try {
        const body = await requestJson<RadiusHistory | null>(
          `/api/v1/devices/cameras/${encodeURIComponent(deviceId)}/radius`,
        );
        if (active) setHistory(body);
      } catch {
        // The detection cost panel shows that the camera does not answer.
        if (active) setHistory(null);
      } finally {
        if (active) timer = window.setTimeout(() => void poll(), POLL_MS);
      }
    }
    void poll();
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [deviceId, visible]);

  useEffect(() => {
    const element = canvas.current;
    const context = element?.getContext('2d');
    if (!element || !context) return;
    const ratio = window.devicePixelRatio || 1;
    const width = element.clientWidth;
    element.width = Math.round(width * ratio);
    element.height = Math.round(PLOT_HEIGHT * ratio);
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    if (!history) return;
    const style = getComputedStyle(element);
    const token = (name: string) => style.getPropertyValue(name).trim();
    const colors = {
      line: token('--radius-line'),
      median: token('--radius-median'),
      band: token('--radius-band'),
    };
    drawRadius(context, history, { width, height: PLOT_HEIGHT }, colors);
  }, [history, revision]);

  const median = history?.median_px ?? null;
  const spread = history?.spread ?? null;
  const unstable = history !== null && spread !== null && spread > history.max_spread;
  return (
    <figure className="radius-plot" ref={host} aria-label={t('detection.radius.label')}>
      <figcaption>
        <strong>{t('detection.radius.label')}</strong>
        <span className={unstable ? 'radius-unstable' : undefined}>
          {history && median !== null && spread !== null
            ? t(unstable ? 'detection.radius.unstable' : 'detection.radius.stable', {
                median: median.toFixed(1),
                spread: (spread * 100).toFixed(2),
                limit: (history.max_spread * 100).toFixed(0),
              })
            : t('detection.radius.none')}
        </span>
      </figcaption>
      <canvas ref={canvas} data-samples={history?.samples ?? 0} data-bins={history?.bins.length ?? 0} />
      <div className="radius-axis" aria-hidden="true">
        <span>{t('detection.radius.start')}</span>
        <span>{t('detection.radius.now')}</span>
      </div>
    </figure>
  );
}
