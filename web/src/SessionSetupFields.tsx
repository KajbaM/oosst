import { useEffect, useMemo, useState, type Dispatch, type SetStateAction } from 'react';
import { errorMessage, requestJson } from './api';
import { fireModes } from './audioDetection';
import { t, type MessageKey } from './i18n';
import type { Discipline, EquipmentProfile, Shooter } from './types';

/** "Who and what" choices of the New session dialog (docs/13 §4, FR-SES-001). An empty string is no choice. */
export interface SessionSetup {
  shooterId: string;
  equipmentId: string;
  /** The current equipment profile when the dialog opened. */
  currentEquipmentId: string;
  disciplineId: string;
  fireMode: string;
}

export const emptySetup: SessionSetup = {
  shooterId: '',
  equipmentId: '',
  currentEquipmentId: '',
  disciplineId: '',
  fireMode: '',
};

/**
 * The `session.new` fields of the choices. The dialog sends the equipment
 * profile only when the user selects a profile that is not current. The
 * station then makes it current.
 */
export function setupRequest(setup: SessionSetup): Record<string, string> {
  const body: Record<string, string> = {};
  if (setup.shooterId) body.shooter_id = setup.shooterId;
  if (setup.equipmentId && setup.equipmentId !== setup.currentEquipmentId)
    body.equipment_id = setup.equipmentId;
  if (setup.disciplineId) body.discipline_id = setup.disciplineId;
  if (setup.fireMode) body.fire_mode = setup.fireMode;
  return body;
}

const FIRE_MODE_LABELS: Record<string, MessageKey> = {
  dry: 'session.fire.dry',
  air: 'session.fire.air',
  cartridge: 'session.fire.cartridge',
};

interface Props {
  value: SessionSetup;
  setValue: Dispatch<SetStateAction<SessionSetup>>;
  /** Sets the session target to the target of the selected discipline. */
  onTarget: (targetId: string) => void;
}

export default function SessionSetupFields({ value, setValue, onTarget }: Props) {
  const [shooters, setShooters] = useState<Shooter[]>([]);
  const [equipment, setEquipment] = useState<EquipmentProfile[]>([]);
  const [disciplines, setDisciplines] = useState<Discipline[]>([]);
  const [error, setError] = useState('');
  const modes = useMemo(fireModes, []);

  // The lists load each time the dialog opens. Archived shooters are not in the default list.
  useEffect(() => {
    let active = true;
    const fail = (reason: unknown) => {
      if (active) setError(t('session.setupLoadError', { message: errorMessage(reason) }));
    };
    requestJson<{ shooters: Shooter[] }>('/api/v1/shooters')
      .then((body) => active && setShooters(body.shooters))
      .catch(fail);
    requestJson<{ disciplines: Discipline[] }>('/api/v1/disciplines')
      .then((body) => active && setDisciplines(body.disciplines))
      .catch(fail);
    requestJson<{ equipment: EquipmentProfile[]; current_id: string | null }>('/api/v1/equipment')
      .then((body) => {
        if (!active) return;
        setEquipment(body.equipment);
        const current = body.current_id ?? '';
        setValue((setup) => ({ ...setup, equipmentId: current, currentEquipmentId: current }));
      })
      .catch(fail);
    // The fire mode of the microphone is the first choice (Q-SHOT-5).
    requestJson<{ config?: { fire_mode?: string } }>('/api/v1/audio')
      .then((body) => {
        if (!active) return;
        setValue((setup) => ({ ...setup, fireMode: setup.fireMode || body.config?.fire_mode || '' }));
      })
      .catch(fail);
    return () => {
      active = false;
    };
  }, [setValue]);

  return (
    <>
      <label>
        {t('session.shooter')}
        <select
          value={value.shooterId}
          onChange={(event) => setValue({ ...value, shooterId: event.target.value })}
        >
          <option value="">{t('session.noShooter')}</option>
          {shooters.map((shooter) => (
            <option key={shooter.id} value={shooter.id}>
              {shooter.name}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t('session.equipment')}
        <select
          value={value.equipmentId}
          onChange={(event) => setValue({ ...value, equipmentId: event.target.value })}
        >
          {equipment.map((profile) => (
            <option key={profile.id} value={profile.id}>
              {profile.name}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t('session.discipline')}
        <select
          value={value.disciplineId}
          onChange={(event) => {
            const discipline = disciplines.find((item) => item.id === event.target.value);
            setValue({ ...value, disciplineId: event.target.value });
            if (discipline) onTarget(discipline.target_id);
          }}
        >
          <option value="">{t('session.noDiscipline')}</option>
          {disciplines.map((discipline) => (
            <option key={discipline.id} value={discipline.id}>
              {discipline.name}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t('session.fireMode')}
        <select
          value={value.fireMode}
          onChange={(event) => setValue({ ...value, fireMode: event.target.value })}
        >
          {modes.map((mode) => (
            <option key={mode} value={mode}>
              {mode in FIRE_MODE_LABELS ? t(FIRE_MODE_LABELS[mode]) : mode}
            </option>
          ))}
        </select>
      </label>
      {error && (
        <div className="dialog-error" role="alert">
          {error}
        </div>
      )}
    </>
  );
}
