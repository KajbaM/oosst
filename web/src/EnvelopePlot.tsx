import { useEffect, useRef, useState } from 'react';
import { requestJson } from './api';
import type { SoundEvent } from './audioDetection';
import {
  ENVELOPE_WINDOW_US,
  EnvelopeRing,
  type EnvelopeColors,
  type EnvelopeLevels,
  type EnvelopePoint,
  candidateMarkers,
  drawEnvelope,
} from './envelopeRenderer';
import { t } from './i18n';
import { useStateOf } from './useStateOf';

/** `GET /api/v1/audio/envelope` (docs/17 §4). */
interface EnvelopeResponse {
  rate_hz: number;
  window_us: number;
  records: EnvelopePoint[];
}

/** Delay between two envelope reads while the plot is visible. */
const POLL_MS = 100;
const PLOT_HEIGHT = 120;

/** The canvas colours from the design tokens of `AudioSettings.css`. */
function tokenColors(element: Element): EnvelopeColors {
  const style = getComputedStyle(element);
  const token = (name: string) => style.getPropertyValue(name).trim();
  return {
    envelope: token('--envelope-line'),
    noiseFloor: token('--envelope-floor'),
    threshold: token('--envelope-threshold'),
    trigger: token('--envelope-trigger'),
    peakHold: token('--envelope-peak'),
    accepted: token('--envelope-accepted'),
    rejected: token('--envelope-rejected'),
  };
}

interface Props {
  running: boolean;
  levels: EnvelopeLevels;
  events: SoundEvent[] | undefined;
  /** The dBFS range of the plot: the threshold range of the settings schema. */
  min: number;
  max: number;
}

/**
 * The 5 s scrolling envelope plot (FR-SHOT-013, docs/09 §9) with the noise
 * floor, threshold, trigger and peak-hold lines and a marker at each
 * candidate onset. It reads the envelope and draws only while capture runs
 * and the plot is visible.
 */
export default function EnvelopePlot({ running, levels, events, min, max }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const ring = useRef(new EnvelopeRing());
  const [visible, setVisible] = useState(false);
  const [endUs, setEndUs] = useStateOf<number | null>(running, null);
  const [error, setError] = useState('');

  useEffect(() => {
    const element = host.current;
    if (!element) return;
    let inView = false;
    const update = () => setVisible(inView && document.visibilityState === 'visible');
    const observer = new IntersectionObserver((entries) => {
      inView = entries.some((entry) => entry.isIntersecting);
      update();
    });
    observer.observe(element);
    document.addEventListener('visibilitychange', update);
    return () => {
      observer.disconnect();
      document.removeEventListener('visibilitychange', update);
    };
  }, []);

  useEffect(() => {
    if (!running) ring.current.clear();
  }, [running]);

  useEffect(() => {
    if (!running || !visible) return;
    let active = true;
    let timer: number | undefined;
    async function poll() {
      try {
        const since = ring.current.latestUs;
        const query = since === null ? '' : `?since_us=${since}`;
        const body = await requestJson<EnvelopeResponse>(`/api/v1/audio/envelope${query}`);
        if (!active) return;
        ring.current.push(body.records);
        setEndUs(ring.current.latestUs);
        setError('');
      } catch (reason) {
        if (active) setError(reason instanceof Error ? reason.message : String(reason));
      } finally {
        if (active) timer = window.setTimeout(() => void poll(), POLL_MS);
      }
    }
    void poll();
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [running, visible, setEndUs]);

  const markers = candidateMarkers(events, endUs, ENVELOPE_WINDOW_US);
  const { noiseFloor, threshold, trigger, peakHold } = levels;

  useEffect(() => {
    const element = canvas.current;
    const context = element?.getContext('2d');
    if (!element || !context || !visible) return;
    const width = element.clientWidth;
    const ratio = window.devicePixelRatio || 1;
    const pixels = Math.round(width * ratio);
    if (element.width !== pixels) element.width = pixels;
    if (element.height !== Math.round(PLOT_HEIGHT * ratio)) element.height = Math.round(PLOT_HEIGHT * ratio);
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    const points = endUs === null ? [] : ring.current.points(endUs - ENVELOPE_WINDOW_US);
    const drawn = drawEnvelope(context, {
      points,
      endUs,
      windowUs: ENVELOPE_WINDOW_US,
      min,
      max,
      width,
      height: PLOT_HEIGHT,
      levels: { noiseFloor, threshold, trigger, peakHold },
      candidates: markers,
      colors: tokenColors(element),
    });
    element.dataset.points = String(points.length);
    element.dataset.drawn = drawn.join(' ');
  });

  return (
    <figure className="audio-envelope" ref={host} aria-label={t('audio.envelope.label')}>
      <figcaption>
        <span>{t('audio.envelope.label')}</span>
        <span className="audio-envelope-legend">
          <i className="legend-envelope">{t('audio.envelope.envelope')}</i>
          <i className="legend-floor">{t('audio.envelope.noiseFloor')}</i>
          <i className="legend-threshold">{t('audio.envelope.threshold')}</i>
          <i className="legend-trigger">{t('audio.envelope.trigger')}</i>
          <i className="legend-peak">{t('audio.envelope.peakHold')}</i>
        </span>
      </figcaption>
      <div className="audio-envelope-plot">
        <canvas ref={canvas} data-testid="audio-envelope-canvas" data-running={running} />
        {markers.map((marker) => (
          <span
            key={marker.key}
            className={
              marker.accepted ? 'audio-envelope-candidate accepted' : 'audio-envelope-candidate rejected'
            }
            data-testid="audio-envelope-candidate"
            data-left={marker.left}
            title={marker.title}
            aria-label={marker.title}
            style={{ left: `${marker.left}%` }}
          />
        ))}
        {!running && <p className="audio-envelope-idle">{t('audio.envelope.idle')}</p>}
      </div>
      <div className="audio-envelope-axis" aria-hidden="true">
        <span>{t('audio.envelope.start')}</span>
        <span>{t('audio.envelope.now')}</span>
      </div>
      {error && (
        <p className="settings-warning" role="alert">
          {t('audio.envelope.error', { message: error })}
        </p>
      )}
    </figure>
  );
}
