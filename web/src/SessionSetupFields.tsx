import { useEffect, useState, type Dispatch, type SetStateAction } from 'react';
import { errorMessage, requestJson } from './api';
import { t } from './i18n';
import type { Discipline, EquipmentProfile, Shooter } from './types';

/**
 * "Who and what" choices of the New session dialog (docs/13 §4, FR-SES-001).
 * An empty string is no choice. The dialog has no fire mode: the station
 * labels each shot live or dry (FR-SHOT-015).
 */
export interface SessionSetup {
  shooterId: string;
  equipmentId: string;
  /** The current equipment profile when the dialog opened. */
  currentEquipmentId: string;
  disciplineId: string;
}

export const emptySetup: SessionSetup = {
  shooterId: '',
  equipmentId: '',
  currentEquipmentId: '',
  disciplineId: '',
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
  return body;
}

interface Props {
  value: SessionSetup;
  setValue: Dispatch<SetStateAction<SessionSetup>>;
  /** Sets the session target to the target of the selected discipline. */
  onTarget: (targetId: string) => void;
  /** Tells why a list did not load. */
  onError: (message: string) => void;
}

export default function SessionSetupFields({ value, setValue, onTarget, onError }: Props) {
  const [shooters, setShooters] = useState<Shooter[]>([]);
  const [equipment, setEquipment] = useState<EquipmentProfile[]>([]);
  const [disciplines, setDisciplines] = useState<Discipline[]>([]);

  // The lists load each time the dialog opens. Archived shooters are not in the default list.
  useEffect(() => {
    let active = true;
    const fail = (reason: unknown) => {
      if (active) onError(t('session.setupLoadError', { message: errorMessage(reason) }));
    };
    requestJson<{ shooters: Shooter[] }>('/api/v1/shooters')
      .then((body) => {
        if (!active) return;
        setShooters(body.shooters);
        // Another client can archive the shooter of the last dialog.
        setValue((setup) =>
          body.shooters.some((shooter) => shooter.id === setup.shooterId)
            ? setup
            : { ...setup, shooterId: '' },
        );
      })
      .catch(fail);
    requestJson<{ disciplines: Discipline[] }>('/api/v1/disciplines')
      .then((body) => {
        if (!active) return;
        setDisciplines(body.disciplines);
        setValue((setup) =>
          body.disciplines.some((discipline) => discipline.id === setup.disciplineId)
            ? setup
            : { ...setup, disciplineId: '' },
        );
      })
      .catch(fail);
    requestJson<{ equipment: EquipmentProfile[]; current_id: string | null }>('/api/v1/equipment')
      .then((body) => {
        if (!active) return;
        setEquipment(body.equipment);
        const current = body.current_id ?? '';
        setValue((setup) => ({ ...setup, equipmentId: current, currentEquipmentId: current }));
      })
      .catch(fail);
    return () => {
      active = false;
    };
  }, [setValue, onError]);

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
    </>
  );
}
