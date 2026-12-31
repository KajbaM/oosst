import type { ReactNode } from 'react';
import {
  Activity,
  Crosshair,
  History,
  Keyboard,
  LayoutGrid,
  Settings2,
  Wifi,
  WifiOff,
  Wrench,
} from 'lucide-react';
import type { Access } from './access';
import HelpLink from './HelpLink';
import { t } from './i18n';
import { MAIN_CONTENT_ID, tabListKeyDown } from './keyboard';
import LanguageSelect from './LanguageSelect';
import { sessionClock, statusText } from './sessionWords';
import { laneLabel, type StreamStatus } from './stream';
import ThemeSelect from './ThemeSelect';
import type { Snapshot } from './types';
import type { ViewName } from './viewAddress';

const TABS = [
  { name: 'live', label: 'app.live', Icon: Crosshair },
  { name: 'coach', label: 'coach.tab', Icon: LayoutGrid },
  { name: 'settings', label: 'app.settings', Icon: Settings2 },
  { name: 'history', label: 'app.history', Icon: History },
  { name: 'tools', label: 'app.tools', Icon: Wrench },
  { name: 'diagnostics', label: 'app.diagnostics', Icon: Activity },
] as const;

/** The top bar of the station: the views, the lane, the role, the connection and the session (docs/13 §2). */
export default function TopBar({
  view,
  onView,
  settings,
  streamStatus,
  role,
  snapshot,
  shots,
  onHelp,
  children,
}: {
  view: ViewName;
  onView: (view: ViewName) => void;
  /** The client can open the Settings view. */
  settings: boolean;
  streamStatus: StreamStatus | null;
  role: Access['role'];
  snapshot: Snapshot;
  /** The number of shots of the result, as in the session bar. */
  shots: number;
  onHelp: () => void;
  /** The readiness indicator. */
  children: ReactNode;
}) {
  const connected = streamStatus?.state === 'connected';
  const station = streamStatus?.station;
  const lane = station && laneLabel({ name: station.name, number: station.lane_number });
  const tabs = TABS.filter((tab) => settings || tab.name !== 'settings');
  return (
    <header className="topbar">
      <a
        className="skip-link"
        href={`#${MAIN_CONTENT_ID}`}
        onClick={(event) => {
          // The link moves the focus only: the hash selects the Settings group and the tool.
          event.preventDefault();
          document.getElementById(MAIN_CONTENT_ID)?.focus();
        }}
      >
        {t('app.skipToContent')}
      </a>
      <a className="wordmark" href="/" aria-label={t('app.oosstLiveTraining')}>
        <span className="wordmark-mark">
          <Crosshair size={19} strokeWidth={2.2} />
        </span>
        <span>
          {t('app.oosst')}
          <span className="wordmark-sub">{t('app.rangeStation')}</span>
        </span>
      </a>
      <div className="topbar-right">
        <div
          className="view-switch"
          role="tablist"
          aria-label={t('app.stationViews')}
          onKeyDown={tabListKeyDown}
        >
          {tabs.map(({ name, label, Icon }) => (
            <button
              key={name}
              role="tab"
              aria-selected={view === name}
              className={view === name ? 'view-tab active' : 'view-tab'}
              onClick={() => onView(name)}
            >
              <Icon size={14} /> {t(label)}
            </button>
          ))}
        </div>
        <span className="topbar-divider" />
        <HelpLink page={view} label={t('help.short')} />
        <ThemeSelect />
        <LanguageSelect />
        {lane && (
          <span
            className="lane-badge"
            aria-label={t('app.lane')}
            title={`${t('app.laneNameNumber')}: ${lane}`}
          >
            {lane}
          </span>
        )}
        {role && (
          <span className="role-badge" aria-label={t('role.label')} data-role={role}>
            {t(`role.${role}`)}
          </span>
        )}
        <span
          className={`connection ${connected ? 'is-online' : ''}`}
          data-stream-state={streamStatus?.state ?? 'connecting'}
          data-stream-protocol={streamStatus?.protocol ?? ''}
          data-stream-gaps={streamStatus?.gaps ?? 0}
          data-stream-reconnects={streamStatus?.reconnects ?? 0}
          data-aim-first-seq={streamStatus?.aimFirstSeq ?? ''}
          data-aim-last-seq={streamStatus?.aimLastSeq ?? ''}
          data-aim-received={streamStatus?.aimReceived ?? 0}
          title={connected ? t('app.stationConnected') : undefined}
        >
          {connected ? <Wifi size={15} /> : <WifiOff size={15} />}
          <span className="connection-text">
            {connected ? t('app.stationConnected') : t('app.waitingStation')}
          </span>
        </span>
        <span className="topbar-divider" />
        {children}
        {view !== 'live' && snapshot.session_id && (
          <span className={`topbar-session status-${snapshot.status}`} aria-label={t('app.sessionStatus')}>
            {t('app.sessionStatusLine', {
              status: statusText(snapshot.status),
              clock: sessionClock(snapshot.elapsed_us),
              shots,
            })}
          </span>
        )}
        <button
          type="button"
          className="topbar-help"
          aria-label={t('app.keyboardShortcuts')}
          title={t('app.keyboardShortcutsTitle')}
          onClick={onHelp}
        >
          <Keyboard size={15} />
        </button>
      </div>
    </header>
  );
}
