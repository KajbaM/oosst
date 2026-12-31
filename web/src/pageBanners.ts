import { t } from './i18n';
import type { Banner } from './Notifications';
import { READINESS_BANNER_ID, withReadinessLine, type ReadinessLine } from './readiness';
import { bannerGroup, type SettingsGroup } from './settingsGroups';

/** The banners that a view does not show, although their condition can exist (FR-UI-004). */
const HIDDEN_OUTSIDE_LIVE = [READINESS_BANNER_ID];
// The Settings view shows the missing scale and the wizard itself.
const HIDDEN_IN_SETTINGS = [READINESS_BANNER_ID, 'calibration'];

export function hiddenBanners(view: string): string[] | undefined {
  return view === 'live' ? undefined : view === 'settings' ? HIDDEN_IN_SETTINGS : HIDDEN_OUTSIDE_LIVE;
}

/** The banners of the page with their actions (FR-UI-004, FR-SET-013). */
export function pageBanners({
  view,
  station,
  line,
  settingsTab,
  openSettings,
}: {
  view: string;
  station: Omit<Banner, 'action'>[];
  /** The readiness line of the Live view, else null (FR-PRO-003). */
  line: ReadinessLine | null;
  /** True when the role of this client has the Settings view. */
  settingsTab: boolean;
  openSettings: (group: SettingsGroup) => void;
}): Banner[] {
  const hidden = hiddenBanners(view) ?? [];
  const settingsAction = (group: SettingsGroup) => ({
    label: t('app.openSettings'),
    onClick: () => openSettings(group),
  });
  return withReadinessLine(station, line)
    .filter((banner) => !hidden.includes(banner.id))
    .map((banner) => {
      if (banner.id === READINESS_BANNER_ID)
        return line && settingsTab ? { ...banner, action: settingsAction(line.group) } : banner;
      // A tablet in full screen has no reload control of its own.
      if (banner.id === 'version')
        return {
          ...banner,
          action: { label: t('viewError.reload'), onClick: () => window.location.reload() },
        };
      const group = bannerGroup(banner.id);
      return group ? { ...banner, action: settingsAction(group) } : banner;
    });
}
