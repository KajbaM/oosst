import { useCallback, useEffect, useRef, useState, type FormEvent } from 'react';
import { requestJson } from './api';
import { useAppSetting } from './appSettings';
import { t } from './i18n';
import { dialogPreset } from './newSessionPreset';
import type { InputMode } from './SessionInputSource';
import { rememberedPreset, useSessionMemory } from './sessionMemory';
import { emptyMetaText, metaRequest, type SessionMetaText } from './sessionMeta';
import { emptySetup, setupRequest, type SessionSetup } from './SessionSetupFields';
import type { PresetSummary, Snapshot } from './types';

/** An entry of the target list. */
export interface TargetName {
  id: string;
  name: string;
}

/** The target of the dialog before the station gives one. */
export const DEFAULT_TARGET_ID = 'issf_10m_air_pistol';

/** The values of the New session dialog and their changes. */
export type NewSessionForm = ReturnType<typeof useNewSession>['form'];

/**
 * The state of the New session dialog (FR-SES-001, FR-SES-012). It lives
 * longer than the dialog: a user who closes the dialog, for example for the
 * camera setup, finds the same values again. `setError` gets the error of a
 * failed creation, and `onCreated` gets the snapshot of the new session.
 */
export function useNewSession({
  setError,
  onCreated,
}: {
  setError: (text: string) => void;
  onCreated: (snapshot: Snapshot) => void;
}) {
  const [creating, setCreating] = useState(false);
  const [presets, setPresets] = useState<PresetSummary[]>([]);
  const [targets, setTargets] = useState<TargetName[]>([]);
  // The choice of the user in the dialog; `null` uses the station setting.
  const [chosenPreset, setChosenPreset] = useState<string | null>(null);
  // The dialog starts with the choices of the last session (FR-SES-012).
  const [memory, setMemory] = useSessionMemory();
  const defaultPreset = useAppSetting<string>('session.default_preset');
  const presetId = dialogPreset(
    chosenPreset ?? rememberedPreset(memory, defaultPreset),
    defaultPreset,
    presets,
  );
  const [setup, setSetup] = useState<SessionSetup>({
    ...emptySetup,
    shooterId: memory?.shooterId ?? '',
    disciplineId: memory?.disciplineId ?? '',
  });
  const [title, setTitle] = useState(memory?.title ?? t('app.practiceSession'));
  const [metaText, setMetaText] = useState<SessionMetaText>(emptyMetaText);
  const [inputMode, setInputMode] = useState<InputMode>('camera');
  const [selectedTarget, setSelectedTarget] = useState(memory?.targetId ?? DEFAULT_TARGET_ID);
  // Each failed "Create session" scrolls to its error, also when the same
  // error is still there. An error of the stream does not scroll the form.
  const [failures, setFailures] = useState(0);
  const memoryRef = useRef(memory);
  useEffect(() => {
    memoryRef.current = memory;
  }, [memory]);
  // Read the presets again when the New session dialog opens: Settings →
  // Presets can add or delete a custom preset (FR-MOD-005).
  useEffect(() => {
    if (!creating) return;
    let active = true;
    requestJson<PresetSummary[]>('/api/v1/presets')
      .then((items) => {
        if (!active) return;
        setPresets(items);
      })
      // The list of the last read stays; the station checks the id at session.new.
      .catch(() => undefined);
    // Settings → Targets can add or delete a custom target (FR-SCO-008).
    requestJson<TargetName[]>('/api/v1/targets')
      .then((items) => {
        if (!active) return;
        setTargets(items);
        // The target of the last session can be a deleted custom target.
        setSelectedTarget((id) => (items.some((item) => item.id === id) ? id : DEFAULT_TARGET_ID));
      })
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, [creating]);

  /** The lists of the first read of the page. */
  const receiveLists = useCallback((presetList: PresetSummary[], targetList: TargetName[]) => {
    setPresets(presetList);
    setTargets(targetList);
  }, []);
  /** Without a last session of this browser, the dialog starts with the target of the station. */
  const followStation = useCallback((targetId: string) => {
    if (!memoryRef.current) setSelectedTarget(targetId);
  }, []);
  // Each new session starts with the camera, also after a session with the
  // simulator (FR-SES-001).
  const showForm = () => {
    setError('');
    setInputMode('camera');
    setCreating(true);
  };

  // A double click must not ask for two sessions. The ref counts at once;
  // the state shows it on the button.
  const sending = useRef(false);
  const [busy, setBusy] = useState(false);
  const create = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (sending.current) return;
    sending.current = true;
    setBusy(true);
    setError('');
    try {
      const meta = metaRequest(metaText);
      if (!meta) throw new Error(t('session.conditionsError'));
      const created = await requestJson<Snapshot>('/api/v1/session', {
        method: 'POST',
        body: JSON.stringify({
          title,
          target_id: selectedTarget,
          input_mode: inputMode,
          preset: presetId,
          ...setupRequest(setup),
          ...meta,
        }),
      });
      onCreated(created);
      setCreating(false);
      setMemory({
        title,
        targetId: selectedTarget,
        presetId,
        defaultPreset,
        shooterId: setup.shooterId,
        disciplineId: setup.disciplineId,
      });
      setChosenPreset(null);
      // The notes, tags and conditions belong to one session (FR-SES-008).
      setMetaText(emptyMetaText);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : t('app.couldNotCreateSession'));
      setFailures((count) => count + 1);
    } finally {
      sending.current = false;
      setBusy(false);
    }
  };

  return {
    creating,
    setCreating,
    targets,
    memory,
    receiveLists,
    followStation,
    showForm,
    form: {
      presets,
      targets,
      presetId,
      setPreset: setChosenPreset,
      setup,
      setSetup,
      title,
      setTitle,
      metaText,
      setMetaText,
      inputMode,
      setInputMode,
      selectedTarget,
      setSelectedTarget,
      failures,
      busy,
      create,
    },
  };
}
