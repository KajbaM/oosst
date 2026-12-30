import { useEffect, type Dispatch, type SetStateAction } from 'react';
import { t } from './i18n';
import type { Discipline, EquipmentProfile, Shooter } from './types';
import { untilLoaded, useLoad } from './useLoad';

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
  /** Tells why a list did not load; an empty text after a good read. */
  onError: (message: string) => void;
}

export default function SessionSetupFields({ value, setValue, onTarget, onError }: Props) {
  // The lists load each time the dialog opens. Archived shooters are not in
  // the default list. A failed read starts again (NFR-USA-010).
  const once = { pollMs: untilLoaded };
  const shooterList = useLoad<{ shooters: Shooter[] }>('/api/v1/shooters', once);
  const disciplineList = useLoad<{ disciplines: Discipline[] }>('/api/v1/disciplines', once);
  const equipmentList = useLoad<{ equipment: EquipmentProfile[]; current_id: string | null }>(
    '/api/v1/equipment',
    once,
  );
  const shooters = shooterList.data?.shooters ?? [];
  const disciplines = disciplineList.data?.disciplines ?? [];
  const equipment = equipmentList.data?.equipment ?? [];
  const error = shooterList.error ?? disciplineList.error ?? equipmentList.error;
  useEffect(
    () => onError(error === null ? '' : t('session.setupLoadError', { message: error })),
    [error, onError],
  );
  // Another client can archive the shooter of the last dialog.
  useEffect(() => {
    const list = shooterList.data?.shooters;
    if (list)
      setValue((setup) =>
        list.some((shooter) => shooter.id === setup.shooterId) ? setup : { ...setup, shooterId: '' },
      );
  }, [shooterList.data, setValue]);
  useEffect(() => {
    const list = disciplineList.data?.disciplines;
    if (list)
      setValue((setup) =>
        list.some((discipline) => discipline.id === setup.disciplineId)
          ? setup
          : { ...setup, disciplineId: '' },
      );
  }, [disciplineList.data, setValue]);
  useEffect(() => {
    if (!equipmentList.data) return;
    const current = equipmentList.data.current_id ?? '';
    setValue((setup) => ({ ...setup, equipmentId: current, currentEquipmentId: current }));
  }, [equipmentList.data, setValue]);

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
