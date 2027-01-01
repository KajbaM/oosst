import { useCallback, useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { Camera, Crosshair, Gauge, Library, Mic, ScanSearch, Server } from 'lucide-react';
import { t } from './i18n';
import {
  DEFAULT_SETTINGS_GROUP,
  groupForKey,
  SETTINGS_GROUP_KEY,
  SETTINGS_GROUP_VIEW,
  settingsGroupCodec,
  settingsGroupFromHash,
  settingsHash,
  shownGroup,
  visibleGroups,
  type SettingsGroup,
} from './settingsGroups';
import { useUiMode } from './uiMode';
import { readView, writeView } from './viewSettings';
import './SettingsNav.css';

const ICONS = {
  camera: Camera,
  detection: ScanSearch,
  calibration: Crosshair,
  sound: Mic,
  display: Gauge,
  library: Library,
  station: Server,
} as const satisfies Record<SettingsGroup, unknown>;

/**
 * The selected group of the Settings view (FR-SET-013, docs/13 §7). A
 * `#settings/<group>` link wins over the group that this browser stored in
 * `oosst.v1.view.settings.group`. Each selection stores the group and
 * writes the hash, so a reload and a copied link show the same group. A
 * group without a tab in the UI mode gives the nearest visible group; the
 * advanced mode then shows the selected group again (FR-UI-008).
 */
export function useSettingsGroup(): [SettingsGroup, (group: SettingsGroup) => void] {
  const [mode] = useUiMode();
  const [selected, setGroup] = useState<SettingsGroup>(
    () =>
      settingsGroupFromHash(window.location.hash) ??
      readView(SETTINGS_GROUP_VIEW, SETTINGS_GROUP_KEY, settingsGroupCodec, DEFAULT_SETTINGS_GROUP),
  );
  useEffect(() => {
    const follow = () => {
      const next = settingsGroupFromHash(window.location.hash);
      if (next) setGroup(next);
    };
    window.addEventListener('hashchange', follow);
    return () => window.removeEventListener('hashchange', follow);
  }, []);
  const group = shownGroup(mode, selected);
  useEffect(() => {
    writeView(SETTINGS_GROUP_VIEW, SETTINGS_GROUP_KEY, settingsGroupCodec, group);
    const hash = settingsHash(group);
    if (window.location.hash !== hash)
      window.history.replaceState(null, '', `${window.location.pathname}${window.location.search}${hash}`);
  }, [group]);
  return [group, useCallback((next: SettingsGroup) => setGroup(next), [])];
}

/**
 * The vertical tab list of the Settings groups (FR-SET-013). Only the
 * selected tab is in the Tab order (roving tabindex). The arrow keys, Home
 * and End select another group and move the focus to it.
 */
export default function SettingsNav({
  group,
  onSelect,
}: {
  group: SettingsGroup;
  onSelect: (group: SettingsGroup) => void;
}) {
  const [mode] = useUiMode();
  const groups = visibleGroups(mode);
  const list = useRef<HTMLDivElement>(null);
  const tabs = useRef<Partial<Record<SettingsGroup, HTMLButtonElement | null>>>({});

  // On a narrow screen the list is a row that scrolls. Only the row moves, not the page.
  useEffect(() => {
    const [row, tab] = [list.current, tabs.current[group]];
    if (!row || !tab) return;
    const [view, box] = [row.getBoundingClientRect(), tab.getBoundingClientRect()];
    row.scrollLeft += (box.left + box.right - view.left - view.right) / 2;
  }, [group]);

  function keyDown(event: KeyboardEvent<HTMLButtonElement>) {
    const next = groupForKey(groups, group, event.key);
    if (!next) return;
    event.preventDefault();
    onSelect(next);
    tabs.current[next]?.focus();
  }

  return (
    <div
      ref={list}
      className="settings-nav"
      role="tablist"
      aria-orientation="vertical"
      aria-label={t('settings.nav.label')}
    >
      {groups.map((item) => {
        const Icon = ICONS[item];
        const selected = item === group;
        return (
          <button
            key={item}
            ref={(element) => {
              tabs.current[item] = element;
            }}
            type="button"
            role="tab"
            id={`settings-tab-${item}`}
            aria-selected={selected}
            aria-controls="settings-panel"
            tabIndex={selected ? 0 : -1}
            className={selected ? 'settings-nav-tab active' : 'settings-nav-tab'}
            onClick={() => onSelect(item)}
            onKeyDown={keyDown}
          >
            <Icon size={15} aria-hidden="true" /> {t(`settings.nav.${item}`)}
          </button>
        );
      })}
    </div>
  );
}
