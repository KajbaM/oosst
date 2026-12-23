import { useEffect, useMemo, useState } from 'react';
import { requestJson } from './api';
import {
  delayBounds,
  delayPatch,
  detectionFields,
  fieldPatch,
  forcedGates,
  gateLabel,
  gatePatch,
  gates,
  parseField,
  type DetectionSettingsDoc,
  type FireKind,
  type NumericField,
  type TaughtFingerprint,
  type TeachRun,
} from './audioDetection';
import { EquipmentNote } from './EquipmentProfiles';
import { t } from './i18n';
import SettingsField from './SettingsField';
import { settingField } from './settingFields';
import ShotTeaching from './ShotTeaching';
import { useHiddenSettings } from './uiMode';

const PRESET = settingField('audio.preset');
const SNIPPETS = settingField('audio.save_snippets');
/** The shot delay of each fire kind (FR-SHOT-007). */
const DELAYS = [
  { kind: 'live', field: settingField('shot.delay_us.live') },
  { kind: 'dry', field: settingField('shot.delay_us.dry') },
] as const;

interface Props {
  /** The capture runs (a teach run needs it). */
  running: boolean;
  /** The taught fingerprint of each fire kind (`null` = none). */
  fingerprints: Partial<Record<FireKind, TaughtFingerprint | null>>;
  /** The active teach run, or `null`. */
  teach: TeachRun | null;
  /** Called after a change, so the status poll picks it up. */
  onChanged: () => void;
}

/**
 * Shot detection settings (docs/09 §5, appendix A): the teach runs and the
 * fire kind before teaching, the preset, the onset and gate thresholds,
 * the gate switches with plain names, the shot delay of each fire kind and
 * the snippet policy. Every change is a validated patch of
 * `/api/v1/settings/app` and applies live. The simple mode hides the
 * advanced settings (FR-UI-008).
 */
export default function AudioDetection({ running, fingerprints, teach, onChanged }: Props) {
  const fields = useMemo(() => detectionFields(), []);
  const gateList = useMemo(() => gates(), []);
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
      <ShotTeaching
        running={running}
        fingerprints={fingerprints}
        teach={teach}
        untaught={
          typeof settings?.shot.untaught_fire_kind === 'string' ? settings.shot.untaught_fire_kind : null
        }
        onUntaught={(kind) => void patch({ shot: { untaught_fire_kind: kind } })}
        onChanged={onChanged}
      />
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
      <fieldset className="audio-gate-list" hidden={!anyGateShown}>
        <legend>{t('audioDetection.shotGates')}</legend>
        <div className="settings-fields">
          {gateList.map((gate) => {
            const isForced = forced.includes(gate.name);
            const label = gateLabel(gate.key);
            return (
              <SettingsField
                key={gate.key}
                field={settingField(`shot.gates.${gate.key}`)}
                text={String(Boolean(settings?.shot.gates[gate.key]) || isForced)}
                label={label}
                help={
                  isForced
                    ? t('audioDetection.presetForces', { preset, gate: label })
                    : gate.key === 'fingerprint'
                      ? t('audioDetection.gate.fingerprintHelp')
                      : undefined
                }
                disabled={!settings || isForced}
                onChange={() => undefined}
                onCommit={(text) => void patch(gatePatch(gate.key, text === 'true'))}
              />
            );
          })}
        </div>
      </fieldset>
      <div className="settings-fields">
        {DELAYS.map(({ kind, field }) => {
          const id = `shot.delay_us.${kind}`;
          return (
            <SettingsField
              key={id}
              field={field}
              text={texts[id] ?? String(settings?.shot.delay_us[kind] ?? 0)}
              label={t(`audioDetection.shotDelay.${kind}`)}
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
      {error && (
        <div className="settings-warning" role="alert">
          {error}
        </div>
      )}
    </details>
  );
}
