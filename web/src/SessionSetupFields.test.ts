import { describe, expect, it } from 'vitest';
import { emptySetup, setupRequest } from './SessionSetupFields';

describe('fr_ses_001 session setup request', () => {
  it('sends the choices and omits the current equipment profile', () => {
    const setup = { ...emptySetup, equipmentId: 'a', currentEquipmentId: 'a' };
    expect(setupRequest(setup)).toEqual({});
    expect(
      setupRequest({ ...setup, equipmentId: 'b', shooterId: 's', disciplineId: '10m_air_pistol' }),
    ).toEqual({
      shooter_id: 's',
      equipment_id: 'b',
      discipline_id: '10m_air_pistol',
    });
  });

  it('fr_shot_015_sends_no_fire_mode', () => {
    // The station labels each shot live or dry: `fire_mode` gives 400.
    const body = setupRequest({ ...emptySetup, shooterId: 's', disciplineId: '10m_air_pistol' });
    expect(body).not.toHaveProperty('fire_mode');
  });
});
