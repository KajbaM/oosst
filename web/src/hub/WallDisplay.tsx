import { useEffect, useRef, useState, type ReactNode } from 'react';
import { X } from 'lucide-react';
import { t } from '../i18n';
import { nextPage, type Block } from './wallPages';

/** The time that each page of a long list shows. */
const PAGE_MS = 10_000;

/**
 * The rows of the tables in `area`, each with the headings that show above
 * it, and the texts between the tables.
 */
function blocksOf(area: HTMLElement): Block[] {
  const origin = area.getBoundingClientRect().top - area.scrollTop;
  return [...area.querySelectorAll('table, p')].flatMap((part) => {
    if (!(part instanceof HTMLTableElement)) {
      const box = part.getBoundingClientRect();
      return [{ top: box.top - origin, bottom: box.bottom - origin }];
    }
    const table = part;
    const heading = table.tHead?.getBoundingClientRect().height ?? 0;
    return [...table.querySelectorAll('tbody tr')].map((row, index) => {
      const box = row.getBoundingClientRect();
      const top = index === 0 ? table.getBoundingClientRect().top : box.top - heading;
      return { top: top - origin, bottom: box.bottom - origin };
    });
  });
}

/** Keeps the screen on where the browser permits it (not on a page without HTTPS). */
function useScreenOn() {
  useEffect(() => {
    let lock: WakeLockSentinel | null = null;
    let ended = false;
    const ask = () => {
      if (document.visibilityState !== 'visible' || !('wakeLock' in navigator)) return;
      navigator.wakeLock.request('screen').then(
        (granted) => {
          if (ended) void granted.release();
          else lock = granted;
        },
        () => undefined,
      );
    };
    ask();
    // The browser ends the lock when the page is hidden.
    document.addEventListener('visibilitychange', ask);
    return () => {
      ended = true;
      document.removeEventListener('visibilitychange', ask);
      void lock?.release();
    };
  }, []);
}

/**
 * The results without controls for a screen on the wall (FR-HUB-016). A list
 * that is longer than the screen turns its pages. Escape and the end of the
 * full screen close it.
 */
export default function WallDisplay({
  title,
  onClose,
  children,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
}) {
  const area = useRef<HTMLDivElement>(null);
  const [now, setNow] = useState(() => new Date());
  useScreenOn();
  useEffect(() => {
    const pages = window.setInterval(() => {
      const box = area.current;
      if (box) box.scrollTop = nextPage(blocksOf(box), box.scrollTop, box.clientHeight);
    }, PAGE_MS);
    const clock = window.setInterval(() => setNow(new Date()), 1000);
    return () => {
      window.clearInterval(pages);
      window.clearInterval(clock);
    };
  }, []);
  useEffect(() => {
    const key = (event: KeyboardEvent) => event.key === 'Escape' && onClose();
    const full = () => !document.fullscreenElement && onClose();
    window.addEventListener('keydown', key);
    document.addEventListener('fullscreenchange', full);
    return () => {
      window.removeEventListener('keydown', key);
      document.removeEventListener('fullscreenchange', full);
    };
  }, [onClose]);
  return (
    <div className="hub-wall" role="dialog" aria-modal="true" aria-label={t('hub.wall.label')}>
      <header className="hub-wall-header">
        <h2>{title}</h2>
        <time>{now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</time>
        <button
          type="button"
          autoFocus
          className="button button-secondary"
          aria-label={t('hub.wall.close')}
          title={t('hub.wall.close')}
          onClick={onClose}
        >
          <X size={18} />
        </button>
      </header>
      <div className="hub-wall-area" ref={area}>
        {children}
      </div>
    </div>
  );
}
