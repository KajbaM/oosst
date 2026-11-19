import { useEffect, useState } from 'react';
import { Server } from 'lucide-react';
import { requestJson } from './api';
import { t } from './i18n';
import SettingsForm, { type Choice } from './SettingsForm';
import type { PresetSummary } from './types';

/**
 * Settings → Station (FR-SET-001, docs/13 §7.4): the session defaults, the
 * lane, the data storage and the status bar warnings. Each group is a
 * generic settings form.
 */
export default function StationSettings() {
  const [presets, setPresets] = useState<Choice[] | null>(null);

  useEffect(() => {
    let active = true;
    void requestJson<PresetSummary[]>('/api/v1/presets')
      .then((list) => active && setPresets(list.map((preset) => ({ value: preset.id, label: preset.name }))))
      // Without the list, the preset field is a text input.
      .catch(() => active && setPresets([]));
    return () => {
      active = false;
    };
  }, []);

  return (
    <section className="settings-band" aria-labelledby="station-settings-title">
      <div className="settings-section-heading">
        <span className="settings-section-icon">
          <Server size={17} />
        </span>
        <div>
          <span className="eyebrow">{t('settings.station.eyebrow')}</span>
          <h2 id="station-settings-title">{t('settings.station.title')}</h2>
        </div>
      </div>
      <SettingsForm
        group="sessions"
        choices={presets && presets.length > 0 ? { 'session.default_preset': presets } : {}}
      />
      <SettingsForm group="station" />
      <SettingsForm group="storage" />
      <SettingsForm group="footer" />
    </section>
  );
}
