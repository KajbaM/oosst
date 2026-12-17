import { useEffect, useMemo, useState } from 'react';
import { requestJson } from './api';
import {
  delayBounds,
  delayPatch,
  detectionFields,
  fieldPatch,
  forcedGates,
  gatePatch,
  gates,
  parseField,
  type DetectionSettingsDoc,
  type NumericField,
} from './audioDetection';
import { EquipmentNote } from './EquipmentProfiles';
import { t } from './i18n';
import SettingsField from './SettingsField';
import { settingField } from './settingFields';
import { useHiddenSettings } from './uiMode';

const PRESET = settingField('audio.preset');
const SNIPPETS = settingField('audio.save_snippets');
/** The shot delay of each fire kind (FR-SHOT-007). */
const DELAYS = [
  { kind: 'dry', field: settingField('shot.delay_us.dry') },
  { kind: 'live', field: settingField('shot.delay_us.live') },
];

interface Props {
  /** Fire mode of the running capture (or the one selected for the next start). */
  fireMode: string;
  /** Accepted shots available for "Learn my shot", per fire mode. */
  trainingShots: Record<string, number>;
  /** Trained fingerprints per fire mode (`null` = none). */
  fingerprints: Record<string, { shots: number } | null>;
  /** Called after a change, so the status poll picks it up. */
  onChanged: () => void;
}

const MIN_TRAINING = 5;
const MAX_TRAINING = 10;

/**
 * Shot detection settings (docs/09 §5, appendix A): preset, onset and gate
 * thresholds, the one set of G1–G7 switches, the shot delay of each fire
 * kind, the snippet policy and the shot fingerprint of each fire mode.
 * Every change is a validated patch of `/api/v1/settings/app` and applies
 * live.
 */
export default function AudioDetection({ fireMode, trainingShots, fingerprints, onChanged }: Props) {
  const fields = useMemo(detectionFields, []);
  const gateList = useMemo(gates, []);
  // The fingerprints are per fire mode, as the station reports them.
  const modes = Object.keys(fingerprints);
  const [settings, setSettings] = useState<DetectionSettingsDoc | null>(null);
  const [texts, setTexts] = useState<Record<string, string>>({});
  const [error, setError] = useState('');
  // FR-UI-008: the simple mode hides the gate switches.
  const shows = useHiddenSettings(
    gateList.map((gate) => `shot.gates.${gate.key}`),
    settings,
  );
  const gateShown = (key: string) => shows(`shot.gates.${key}`);
  const anyGateShown = gateList.some((gate) => gateShown(gate.key));

  useEffect(() => {
    let active = true;
    requestJson<{ settings: DetectionSettingsDoc }>('/api/v1/settings/app')
      .then((result) => {
        if (active) setSettings(result.settings);
      })
      .catch((reason: unknown) => {
        if (active)
          setError(reason instanceof Error ? reason.message : t('audioDetection.couldNotLoadDetection'));
      });
    return () => {
      active = false;
    };
  }, []);

  async function patch(body: Record<string, unknown>) {
    try {
      const result = await requestJson<{ settings: DetectionSettingsDoc }>('/api/v1/settings/app', {
        method: 'PATCH',
        body: JSON.stringify(body),
      });
      setSettings(result.settings);
      setTexts({});
      setError('');
      onChanged();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('audioDetection.stationDidNotAccept'));
    }
  }

  async function selectPreset(preset: string) {
    try {
      const result = await requestJson<{ settings: DetectionSettingsDoc }>('/api/v1/audio/preset', {
        method: 'PUT',
        body: JSON.stringify({ preset }),
      });
      setSettings(result.settings);
      setTexts({});
      setError('');
      onChanged();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('audioDetection.couldNotSelectPreset'));
    }
  }

  async function train(mode: string) {
    try {
      await requestJson('/api/v1/audio/fingerprint', {
        method: 'POST',
        body: JSON.stringify({ fire_mode: mode, n_shots: Math.min(trainingShots[mode] ?? 0, MAX_TRAINING) }),
      });
      setError('');
      onChanged();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('audioDetection.fingerprintTrainingFailed'));
    }
  }

  async function forget(mode: string) {
    const response = await fetch(`/api/v1/audio/fingerprint/${mode}`, { method: 'DELETE' });
    if (!response.ok && response.status !== 404) setError(t('audioDetection.couldNotDeleteFingerprint'));
    onChanged();
  }

  function value(field: NumericField): number {
    const group = field.group === 'audio' ? settings?.audio : settings?.shot;
    const current = group?.[field.key];
    return typeof current === 'number' ? current : field.defaultValue;
  }

  /** Applies a valid value; an invalid text stays with its problem and is not sent. */
  function commit(field: NumericField, text: string) {
    const parsed = parseField(text, field);
    if (parsed === null) return;
    if (parsed !== value(field)) void patch(fieldPatch(field.group, field.key, parsed));
    else setTexts(({ [`${field.group}.${field.key}`]: _done, ...rest }) => rest);
  }

  const preset = typeof settings?.audio.preset === 'string' ? settings.audio.preset : 'standard';
  const forced = forcedGates(preset);
  const policy = typeof settings?.audio.save_snippets === 'string' ? settings.audio.save_snippets : '';

  return (
    <details className="audio-detection" open>
      <summary>{t('audioDetection.shotDetection')}</summary>
      {/* The audio settings and the fingerprints belong to the current equipment profile (FR-SHOT-005). */}
      <EquipmentNote />
      <div className="settings-fields">
        <SettingsField
          field={PRESET}
          text={preset}
          label={t('audioDetection.audioPreset')}
          disabled={!settings}
          onChange={() => undefined}
          onCommit={(value) => void selectPreset(value)}
        />
        <SettingsField
          field={SNIPPETS}
          text={policy}
          label={t('audioDetection.saveAudioSnippets')}
          disabled={!settings}
          onChange={() => undefined}
          onCommit={(value) => void patch({ audio: { save_snippets: value } })}
        />
        {fields.map((field) => {
          const id = `${field.group}.${field.key}`;
          return (
            <SettingsField
              key={id}
              field={settingField(id)}
              text={texts[id] ?? String(value(field))}
              label={field.unit ? `${field.label} (${field.unit})` : field.label}
              step={field.step}
              disabled={!settings}
              onChange={(text) => setTexts((all) => ({ ...all, [id]: text }))}
              onCommit={(text) => commit(field, text)}
            />
          );
        })}
      </div>
      <table className="audio-gates" aria-label={t('audioDetection.shotGates')} hidden={!anyGateShown}>
        <thead>
          <tr>
            {gateList.map((gate) => (
              <th key={gate.key} hidden={!gateShown(gate.key)}>
                {gate.name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          <tr>
            {gateList.map((gate) => {
              const isForced = forced.includes(gate.name);
              return (
                <td key={gate.key} hidden={!gateShown(gate.key)}>
                  <input
                    type="checkbox"
                    data-setting-key={`shot.gates.${gate.key}`}
                    aria-label={gate.name}
                    title={
                      isForced ? t('audioDetection.presetForces', { preset, gate: gate.name }) : undefined
                    }
                    checked={Boolean(settings?.shot.gates[gate.key]) || isForced}
                    disabled={!settings || isForced}
                    onChange={(event) => void patch(gatePatch(gate.key, event.target.checked))}
                  />
                </td>
              );
            })}
          </tr>
        </tbody>
      </table>
      <div className="settings-fields">
        {DELAYS.map(({ kind, field }) => {
          const id = `shot.delay_us.${kind}`;
          return (
            <SettingsField
              key={id}
              field={field}
              text={texts[id] ?? String(settings?.shot.delay_us[kind] ?? 0)}
              label={t('audioDetection.shotDelays', { mode: kind })}
              step={100}
              disabled={!settings}
              onChange={(text) => setTexts((all) => ({ ...all, [id]: text }))}
              onCommit={(text) => {
                const parsed = parseField(text, delayBounds(kind));
                if (parsed !== null && Number.isInteger(parsed)) void patch(delayPatch(kind, parsed));
              }}
            />
          );
        })}
      </div>
      <table className="audio-gates" aria-label={t('audioDetection.fingerprint')}>
        <thead>
          <tr>
            <th>{t('audioDetection.fireMode')}</th>
            <th>{t('audioDetection.fingerprint')}</th>
          </tr>
        </thead>
        <tbody>
          {modes.map((mode) => {
            const print = fingerprints[mode];
            const available = trainingShots[mode] ?? 0;
            return (
              <tr key={mode} className={mode === fireMode ? 'active' : undefined}>
                <th scope="row">{mode}</th>
                <td className="audio-fingerprint">
                  {print ? (
                    <>
                      <span>{t('audioDetection.shots', { shots: print.shots })}</span>
                      <button className="button button-secondary" onClick={() => void forget(mode)}>
                        {t('audioDetection.forget')}
                      </button>
                    </>
                  ) : (
                    <button
                      className="button button-secondary"
                      disabled={available < MIN_TRAINING}
                      title={t('audioDetection.usesLastAcceptedShots', {
                        available: Math.min(available, MAX_TRAINING),
                        mode,
                        minimum: MIN_TRAINING,
                      })}
                      onClick={() => void train(mode)}
                    >
                      {t('audioDetection.learnMyShot', { available })}
                    </button>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </details>
  );
}
