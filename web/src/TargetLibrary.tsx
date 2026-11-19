import { useEffect, useRef, useState } from 'react';
import { Target as TargetIcon } from 'lucide-react';
import { errorMessage, requestJson } from './api';
import { t } from './i18n';
import { LOGICAL_SIZE, drawTargetFace, prepareCanvas } from './targetRenderer';
import type { Target } from './types';
import './Library.css';

const PREVIEW_PX = 96;

/** A rendered target face from the target definition only (docs/07). */
function TargetPreview({ target, name }: { target: Target; name: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    const pixels = Math.round(PREVIEW_PX * (window.devicePixelRatio || 1));
    const context = prepareCanvas(element, pixels);
    if (!context) return;
    const card = Math.min(target.card.width_mm, target.card.height_mm);
    const center = LOGICAL_SIZE / 2;
    drawTargetFace(
      context,
      target,
      { centerX: center, centerY: center, scale: (LOGICAL_SIZE - 100) / card },
      { paper: '#edece5', showRings: true },
    );
  }, [target]);
  return (
    <canvas
      ref={canvas}
      className="library-preview"
      role="img"
      aria-label={t('targets.preview', { name })}
      style={{ width: PREVIEW_PX, height: PREVIEW_PX }}
    />
  );
}

/**
 * Settings → Targets (docs/13 §7.4; FR-SET-007). The page lists the
 * built-in targets as read-only with a preview. It has no editor control,
 * because the custom target editor (FR-SCO-008) does not exist yet (A11).
 */
export default function TargetLibrary() {
  // The list name of `/api/v1/targets` is the name in the New session dialog.
  const [targets, setTargets] = useState<{ name: string; target: Target }[] | null>(null);
  const [error, setError] = useState('');

  useEffect(() => {
    let active = true;
    void requestJson<{ id: string; name: string }[]>('/api/v1/targets')
      .then((items) =>
        Promise.all(
          items.map(async (item) => ({
            name: item.name,
            target: await requestJson<Target>(`/api/v1/targets/${encodeURIComponent(item.id)}`),
          })),
        ),
      )
      .then((items) => {
        if (active) setTargets(items);
      })
      .catch((reason: unknown) => {
        if (active) setError(t('targets.loadError', { message: errorMessage(reason) }));
      });
    return () => {
      active = false;
    };
  }, []);

  return (
    <section className="settings-band target-library">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <TargetIcon size={17} />
        </span>
        <div>
          <span className="eyebrow">{t('targets.eyebrow')}</span>
          <h2>{t('targets.title')}</h2>
        </div>
      </div>
      {targets === null ? (
        !error && <div className="settings-empty">{t('targets.loading')}</div>
      ) : (
        <ul className="library-list" aria-label={t('targets.listLabel')}>
          {targets.map(({ name, target }) => (
            <li key={target.id} className="library-row">
              <TargetPreview target={target} name={name} />
              <div className="library-identity">
                <strong>{name}</strong>
                <span className="library-tag">{t('targets.readOnly')}</span>
                <span className="library-meta">
                  {t('targets.summary', {
                    rings: target.rings.length,
                    black: target.black.diameter_mm,
                    width: target.card.width_mm,
                    height: target.card.height_mm,
                  })}
                </span>
              </div>
            </li>
          ))}
        </ul>
      )}
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </section>
  );
}
