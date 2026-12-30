import { Server } from 'lucide-react';
import { t } from './i18n';
import SettingsForm from './SettingsForm';
import type { PresetSummary } from './types';
import { untilLoaded, useLoad } from './useLoad';

/**
 * Settings → Station (FR-SET-001, docs/13 §7.4): the session defaults, the
 * lane, the data storage and the status bar warnings. Each group is a
 * generic settings form. A coach gets no field that only the owner can
 * change (FR-NET-003).
 */
export default function StationSettings({ owner = true }: { owner?: boolean }) {
  // Without the list, the preset field is a text input.
  const { data } = useLoad<PresetSummary[]>('/api/v1/presets', { pollMs: untilLoaded });
  const presets = (data ?? []).map((preset) => ({ value: preset.id, label: preset.name }));

  return (
    <section className="settings-band" aria-labelledby="station-settings-title">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Server size={17} />
        </span>
        <div>
          <h2 id="station-settings-title">{t('settings.station.title')}</h2>
        </div>
      </div>
      <SettingsForm
        group="sessions"
        choices={presets.length > 0 ? { 'session.default_preset': presets } : {}}
      />
      <SettingsForm group="station" owner={owner} />
      <SettingsForm group="storage" owner={owner} />
      <SettingsForm group="footer" />
    </section>
  );
}
