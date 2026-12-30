import { useEffect, useRef, useState } from 'react';
import { Camera, Check, Circle, Play, X } from 'lucide-react';
import { errorMessage, requestJson } from './api';
import { formatBytes } from './diagnostics';
import { t } from './i18n';
import { readinessLines, type Readiness } from './readiness';
import { CAMERA_SESSION_ITEMS, missingForCamera } from './SessionInputSource';
import { readinessGroup, type SettingsGroup } from './settingsGroups';
import type { Snapshot } from './types';
import { boolCodec, textCodec, useViewSetting } from './viewSettings';
import './StartGuide.css';

/**
 * The start guide of the Live view (FR-UI-010, docs/13 §3.1) for a station
 * whose camera setup is not complete. It has two choices: a demo with the
 * simulated shooter, and the next step of the camera setup. The guide
 * closes when the setup is complete or when the user hides it. A station
 * with simulated devices has a complete setup, and its guide has the demo only.
 */
export default function StartGuide({
  readiness,
  targetId,
  onSnapshot,
  onOpenSettings,
}: {
  readiness: Readiness;
  targetId: string;
  onSnapshot: (snapshot: Snapshot) => void;
  onOpenSettings: (group: SettingsGroup) => void;
}) {
  const [, setHidden] = useGuideHidden();
  const [, setDemo] = useDemoSession();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const missing = missingForCamera(readiness);
  const lines = readinessLines(readiness, formatBytes);
  const next = missing.at(0);

  async function startDemo() {
    setBusy(true);
    setError('');
    try {
      const session = await requestJson<Snapshot>('/api/v1/session', {
        method: 'POST',
        body: JSON.stringify({
          title: t('guide.demoTitle'),
          target_id: targetId,
          input_mode: 'simulator',
          preset: DEMO_PRESET,
        }),
      });
      setDemo(session.session_id ?? '');
      startedDemo = session.session_id;
      onSnapshot(session);
    } catch (reason) {
      setError(errorMessage(reason));
      setBusy(false);
    }
  }

  return (
    <section className="start-guide" aria-label={t('guide.title')}>
      <div className="start-guide-choice">
        <h2>{t('guide.tryHeading')}</h2>
        <p>{t('guide.tryText')}</p>
        <button
          type="button"
          className="button button-secondary"
          disabled={busy}
          onClick={() => void startDemo()}
        >
          <Play size={15} aria-hidden="true" /> {t('guide.tryButton')}
        </button>
      </div>
      {next && (
        <div className="start-guide-choice">
          <h2>{t('guide.setupHeading')}</h2>
          <ol aria-label={t('guide.steps')}>
            {CAMERA_SESSION_ITEMS.map((key) => {
              const done = !missing.includes(key);
              return (
                <li key={key} data-done={done} aria-current={key === next ? 'step' : undefined}>
                  {done ? <Check size={14} aria-hidden="true" /> : <Circle size={14} aria-hidden="true" />}
                  {t(`readiness.${key}`)}
                  <span className="start-guide-state">{t(done ? 'guide.stepDone' : 'guide.stepOpen')}</span>
                </li>
              );
            })}
          </ol>
          <p>{lines[next]}</p>
          <button
            type="button"
            className="button button-secondary"
            onClick={() => onOpenSettings(readinessGroup(next))}
          >
            <Camera size={15} aria-hidden="true" /> {t(`session.fix.${next}`)}
          </button>
        </div>
      )}
      <button
        type="button"
        className="button button-secondary icon-button start-guide-hide"
        aria-label={t('guide.hide')}
        title={t('guide.hide')}
        onClick={() => setHidden(true)}
      >
        <X size={15} aria-hidden="true" />
      </button>
      {error && (
        <p className="start-guide-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}

/** The demo must not wait for Start, whatever the default preset of the station is. */
const DEMO_PRESET = 'free_training';

/** Whether the user of this browser closed the guide. */
export const useGuideHidden = () => useViewSetting('live', 'start_guide_hidden', boolCodec, false);

/** The id of the last demo session of this browser, or an empty text. */
const useDemoSession = () => useViewSetting('live', 'demo_session', textCodec, '');

/** The demo that the user started a moment ago, until its notice is on the page. */
let startedDemo: string | null = null;

/** The phone layout of the Live view, as in `styles.css`. */
const PHONE = '(max-width: 760px)';

/** What the user sees in the demo session, and the way to the own camera (FR-UI-010). */
export function DemoNotice({
  sessionId,
  running,
  onSetup,
}: {
  sessionId: string | null;
  running: boolean;
  /** Ends a running demo and opens the camera settings; absent without the rights. */
  onSetup?: () => void;
}) {
  const [demo, setDemo] = useDemoSession();
  const notice = useRef<HTMLElement>(null);
  const shown = Boolean(sessionId) && demo === sessionId;
  // On a phone, the top bar and the session bar fill the screen. A new demo
  // moves the page, so that the notice and the target show (FR-UI-010).
  useEffect(() => {
    if (!shown || startedDemo !== sessionId) return;
    startedDemo = null;
    if (window.matchMedia(PHONE).matches) notice.current?.scrollIntoView({ block: 'start' });
  }, [shown, sessionId]);
  if (!shown) return null;
  return (
    <section ref={notice} className="start-guide demo-notice" aria-label={t('guide.demoNotice')}>
      <div className="start-guide-choice">
        <h2>{t('guide.demoHeading')}</h2>
        {onSetup && (
          <button type="button" className="button button-secondary" onClick={onSetup}>
            <Camera size={15} aria-hidden="true" /> {t(running ? 'guide.endDemo' : 'guide.setupHeading')}
          </button>
        )}
        <ul>
          <li>{t('guide.demoTrace')}</li>
          <li>{t('guide.demoShots')}</li>
          <li>{t('guide.demoReplay')}</li>
        </ul>
      </div>
      <button
        type="button"
        className="button button-secondary icon-button start-guide-hide"
        aria-label={t('guide.hide')}
        title={t('guide.hide')}
        onClick={() => setDemo('')}
      >
        <X size={15} aria-hidden="true" />
      </button>
    </section>
  );
}
