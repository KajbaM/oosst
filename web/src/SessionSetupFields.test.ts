import { describe, expect, it } from 'vitest';
import { emptySetup, setupRequest } from './SessionSetupFields';

describe('fr_ses_001 session setup request', () => {
  it('sends the choices and omits the current equipment profile', () => {
    const setup = { ...emptySetup, equipmentId: 'a', currentEquipmentId: 'a', fireMode: 'dry' };
    expect(setupRequest(setup)).toEqual({ fire_mode: 'dry' });
    expect(
      setupRequest({ ...setup, equipmentId: 'b', shooterId: 's', disciplineId: '10m_air_pistol' }),
    ).toEqual({
      shooter_id: 's',
      equipment_id: 'b',
      discipline_id: '10m_air_pistol',
      fire_mode: 'dry',
    });
  });
});
