import { describe, expect, it, vi } from 'vitest';
import type { Banner } from './Notifications';
import { hiddenBanners, pageBanners } from './pageBanners';
import { READINESS_BANNER_ID, type ReadinessLine } from './readiness';

const line: ReadinessLine = { text: 'The scale is missing.', group: 'calibration' } as ReadinessLine;
const station: Banner[] = [
  { id: 'camera', tone: 'error', text: 'No camera.' },
  { id: 'version', tone: 'warn', text: 'Another version.' },
  { id: 'calibration', tone: 'warn', text: 'No scale.' },
];

function banners(view: string, settingsTab = true, openSettings = vi.fn()) {
  return pageBanners({ view, station, line: view === 'live' ? line : null, settingsTab, openSettings });
}

describe('banners of the page', () => {
  it('fr_ui_004 the Settings view does not show the missing scale', () => {
    expect(banners('settings').map((banner) => banner.id)).toEqual(['camera', 'version']);
    expect(banners('history').map((banner) => banner.id)).toEqual(['camera', 'version', 'calibration']);
    expect(hiddenBanners('live')).toBeUndefined();
  });

  it('fr_set_013 the action of a banner opens its settings group', () => {
    const open = vi.fn();
    const shown = banners('live', true, open);
    shown.find((banner) => banner.id === 'camera')?.action?.onClick();
    expect(open).toHaveBeenLastCalledWith('camera');
    shown.find((banner) => banner.id === READINESS_BANNER_ID)?.action?.onClick();
    expect(open).toHaveBeenLastCalledWith('calibration');
  });

  it('fr_ui_004 a role without the Settings view gets no "Open settings"', () => {
    const live = banners('live', false);
    expect(live.map((banner) => banner.id)).toEqual(['camera', 'version', READINESS_BANNER_ID]);
    // The reload of the page needs no role.
    expect(live.filter((banner) => banner.action).map((banner) => banner.id)).toEqual(['version']);
    const history = banners('history', false);
    expect(history.find((banner) => banner.id === 'calibration')?.action).toBeUndefined();
  });
});
