import { useEffect, useMemo, useState } from 'react';
import { requestJson } from './api';
import {
  delayBounds,
  delayPatch,
  detectionFields,
  fieldPatch,
  fireModes,
  forcedGates,
  gateNames,
  gatePatch,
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
 * thresholds, the G1–G7 switches per fire mode, the per-mode shot delay,
 * the snippet policy and the shot fingerprint. Every change is a validated
 * patch of `/api/v1/settings/app` and applies live.
 */
export default function AudioDetection({ fireMode, trainingShots, fingerprints, onChanged }: Props) {
  const fields = useMemo(detectionFields, []);
  const modes = useMemo(fireModes, []);
  const gates = useMemo(gateNames, []);
  const [settings, setSettings] = useState<DetectionSettingsDoc | null>(null);
  const [texts, setTexts] = useState<Record<string, string>>({});
  const [error, setError] = useState('');
  // FR-UI-008: the simple mode hides the gate switches and the shot delays.
  const shows = useHiddenSettings(
    modes.flatMap((mode) => [...gates.map((gate) => `shot.gates.${mode}.${gate}`), `shot.delay_us.${mode}`]),
    settings,
  );
  const gateShown = (gate: string) => modes.every((mode) => shows(`shot.gates.${mode}.${gate}`));
  const delaysShown = modes.every((mode) => shows(`shot.delay_us.${mode}`));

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
      <table className="audio-gates" aria-label={t('audioDetection.shotGatesPerFire')}>
        <thead>
          <tr>
            <th>{t('audioDetection.fireMode')}</th>
            {gates.map((gate) => (
              <th key={gate} hidden={!gateShown(gate)}>
                {gate}
              </th>
            ))}
            <th hidden={!delaysShown}>{t('audioDetection.delays')}</th>
            <th>{t('audioDetection.fingerprint')}</th>
          </tr>
        </thead>
        <tbody>
          {modes.map((mode) => {
            const set = settings?.shot.gates[mode];
            const bounds = delayBounds(mode);
            const delayId = `delay.${mode}`;
            const print = fingerprints[mode];
            const available = trainingShots[mode] ?? 0;
            return (
              <tr key={mode} className={mode === fireMode ? 'active' : undefined}>
                <th scope="row">{mode}</th>
                {gates.map((gate) => {
                  const isForced = forced.includes(gate);
                  return (
                    <td key={gate} hidden={!gateShown(gate)}>
                      <input
                        type="checkbox"
                        data-setting-key={`shot.gates.${mode}.${gate}`}
                        aria-label={`${mode} ${gate}`}
                        title={isForced ? t('audioDetection.presetForces', { preset, gate }) : undefined}
                        checked={Boolean(set?.[gate]) || isForced}
                        disabled={!settings || isForced}
                        onChange={(event) => void patch(gatePatch(mode, gate, event.target.checked))}
                      />
                    </td>
                  );
                })}
                <td hidden={!delaysShown}>
                  <input
                    className="numeric-control"
                    type="number"
                    data-setting-key={`shot.delay_us.${mode}`}
                    aria-label={t('audioDetection.shotDelays', { mode })}
                    min={bounds.min}
                    max={bounds.max}
                    step={100}
                    disabled={!settings}
                    value={texts[delayId] ?? String(settings?.shot.delay_us[mode] ?? 0)}
                    onChange={(event) => setTexts((all) => ({ ...all, [delayId]: event.target.value }))}
                    onBlur={(event) => {
                      const parsed = parseField(event.target.value, bounds);
                      if (parsed !== null && Number.isInteger(parsed)) void patch(delayPatch(mode, parsed));
                      setTexts((all) => {
                        const next = { ...all };
                        delete next[delayId];
                        return next;
                      });
                    }}
                  />
                </td>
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
