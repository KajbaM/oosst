import { describe, expect, it } from 'vitest';
import { LiveShots } from './liveShots';
import type { Shot, Snapshot } from './types';

const shot = (id: number, extra: Partial<Shot> = {}): Shot => ({
  id,
  number: id + 1,
  t_us: (id + 1) * 1_000_000,
  x_mm: id,
  y_mm: 0,
  score_int: 10,
  score_tenths: 100,
  inner_ten: false,
  ...extra,
});

const shots = (count: number): Shot[] => Array.from({ length: count }, (_, id) => shot(id));

const snapshot = (all: Shot[], revision: number, offset = 0, session = 's1'): Snapshot => ({
  session_id: session,
  status: 'running',
  title: 'Live',
  target_id: 'issf_10m_air_pistol',
  input_mode: 'simulator',
  elapsed_us: 0,
  shots: all.slice(offset),
  shots_offset: offset,
  shots_revision: revision,
});

/** A LiveShots with a controllable REST answer. */
function rig(answer: () => Snapshot) {
  const calls: { resolve: () => void }[] = [];
  let loads = 0;
  const live: LiveShots = new LiveShots({
    load: () => {
      loads += 1;
      return new Promise<Snapshot>((resolve) => {
        calls.push({ resolve: () => resolve(answer()) });
      });
    },
    loaded: (loaded) => live.accept(loaded),
  });
  const finish = async () => {
    const call = calls.shift();
    call?.resolve();
    // The promise chain of the load: then, finally.
    for (let step = 0; step < 4; step += 1) await Promise.resolve();
  };
  return { live, finish, loads: () => loads, pending: () => calls.length };
}

describe('FR-NET-010 live shot list', () => {
  it('fr_net_010_load_replaces_the_list_and_the_revision', () => {
    const { live, loads } = rig(() => snapshot(shots(25), 30));
    expect(live.accept(snapshot(shots(25), 30))).toHaveLength(25);
    expect(live.revision).toBe(30);
    expect(loads()).toBe(0);
  });

  it('fr_net_010_state_with_the_same_revision_keeps_the_older_shots', () => {
    const { live, loads } = rig(() => snapshot(shots(25), 30));
    live.accept(snapshot(shots(25), 30));
    const changed = shots(25).map((item) => (item.id === 24 ? { ...item, x_mm: 9 } : item));
    const list = live.accept(snapshot(changed, 30, 5));
    expect(list).toHaveLength(25);
    expect(list[0]).toEqual(shot(0));
    expect(list[24].x_mm).toBe(9);
    expect(loads()).toBe(0);
  });

  it('nfr_perf_015_a_state_with_equal_shots_keeps_the_same_list', () => {
    const { live } = rig(() => snapshot(shots(4), 1));
    const first = live.accept(snapshot(shots(4), 1));
    expect(live.accept(snapshot(shots(4), 1, 2))).toBe(first);
    expect(live.accept(snapshot(shots(4), 1))).toBe(first);
    const changed = shots(4);
    changed[3] = shot(3, { score_tenths: 95 });
    const next = live.accept(snapshot(changed, 2));
    expect(next).not.toBe(first);
    expect(next[2]).toBe(first[2]);
    expect(next[3].score_tenths).toBe(95);
  });

  it('fr_net_010_state_with_a_higher_revision_loads_the_list', async () => {
    const { live, finish, loads } = rig(() => snapshot(shots(26), 32));
    live.accept(snapshot(shots(25), 30));
    expect(live.accept(snapshot(shots(26), 32, 6))).toHaveLength(25);
    expect(loads()).toBe(1);
    await finish();
    expect(live.shots).toHaveLength(26);
    expect(live.revision).toBe(32);
  });

  it('fr_net_010_state_with_a_lower_revision_keeps_the_list', () => {
    const { live, loads } = rig(() => snapshot(shots(25), 30));
    live.accept(snapshot(shots(25), 30));
    expect(live.accept(snapshot(shots(24), 29, 4))).toHaveLength(25);
    expect(live.revision).toBe(30);
    expect(loads()).toBe(0);
  });

  it('fr_net_010_state_with_an_offset_larger_than_the_list_loads', () => {
    const { live, loads } = rig(() => snapshot(shots(25), 30));
    live.accept(snapshot(shots(3), 30));
    live.accept(snapshot(shots(25), 30, 5));
    expect(loads()).toBe(1);
  });

  it('fr_net_010_shot_created_goes_to_its_index', () => {
    const { live } = rig(() => snapshot(shots(3), 3));
    live.accept(snapshot(shots(3), 3));
    const late = shot(7, { t_us: 1_500_000 });
    expect(live.applyShotMessage('shot.created', { ...late, shots_revision: 4, index: 1 })).toBe(true);
    expect(live.shots.map((item) => item.id)).toEqual([0, 7, 1, 2]);
    expect(live.shots[1]).toEqual(late);
    expect(live.revision).toBe(4);
  });

  it('fr_net_010_shot_updated_finds_the_shot_by_id_after_a_renumbering', () => {
    const { live } = rig(() => snapshot(shots(3), 3));
    live.accept(snapshot(shots(3), 3));
    live.applyShotMessage('shot.created', { ...shot(7, { number: 2 }), shots_revision: 4, index: 1 });
    // Shot id 1 now has number 3; the message has the new number.
    live.applyShotMessage('shot.updated', { ...shot(1, { number: 3, x_mm: 5 }), shots_revision: 5 });
    expect(live.shots.map((item) => [item.id, item.number, item.x_mm])).toEqual([
      [0, 1, 0],
      [7, 2, 7],
      [1, 3, 5],
      [2, 3, 2],
    ]);
  });

  it('fr_net_010_metrics_patch_changes_the_metrics_of_each_shot', () => {
    const { live } = rig(() => snapshot(shots(2), 2));
    live.accept(snapshot([shot(0, { metrics: { p10a0: 50, s1: 3 } }), shot(1)], 2));
    live.applyShotMessage('shot.metrics_patch', {
      metrics: { p10a0: { '0': 60, '1': 40 }, da_mm: { '1': 1.5 } },
      shots_revision: 3,
    });
    expect(live.shots[0].metrics).toEqual({ p10a0: 60, s1: 3 });
    expect(live.shots[1].metrics).toEqual({ p10a0: 40, da_mm: 1.5 });
    expect(live.revision).toBe(3);
  });

  it('fr_net_010_a_missed_revision_loads_and_old_messages_are_ignored', async () => {
    const { live, finish, loads } = rig(() => snapshot(shots(5), 10));
    live.accept(snapshot(shots(3), 8));
    expect(live.applyShotMessage('shot.updated', { ...shot(0), shots_revision: 8 })).toBe(false);
    expect(loads()).toBe(0);
    expect(live.applyShotMessage('shot.created', { ...shot(4), shots_revision: 10, index: 4 })).toBe(false);
    expect(loads()).toBe(1);
    await finish();
    expect(live.shots).toHaveLength(5);
    expect(live.revision).toBe(10);
  });

  it('fr_net_010_another_session_replaces_or_loads_the_list', () => {
    const { live, loads } = rig(() => snapshot(shots(25), 4, 0, 's2'));
    live.accept(snapshot(shots(25), 30));
    // A complete list of the new session: no load.
    expect(live.accept(snapshot(shots(2), 2, 0, 's2'))).toHaveLength(2);
    expect(live.revision).toBe(2);
    expect(loads()).toBe(0);
    // A bounded list of another session: load.
    live.accept(snapshot(shots(25), 40, 5, 's3'));
    expect(loads()).toBe(1);
  });

  it('fr_net_010_a_gap_on_the_shot_or_state_channel_loads', () => {
    const { live, loads } = rig(() => snapshot(shots(3), 3));
    live.accept(snapshot(shots(3), 3));
    live.gap('aim');
    expect(loads()).toBe(0);
    live.gap('shot');
    expect(loads()).toBe(1);
  });

  it('fr_net_010_one_load_at_a_time_and_one_more_after_a_newer_message', async () => {
    let answer = snapshot(shots(5), 10);
    const { live, finish, loads, pending } = rig(() => answer);
    live.accept(snapshot(shots(3), 3));
    live.gap('state');
    live.gap('shot');
    expect(loads()).toBe(1);
    // A message newer than the answer comes during the load.
    live.applyShotMessage('shot.created', { ...shot(5), shots_revision: 11, index: 5 });
    expect(loads()).toBe(1);
    await finish();
    expect(live.revision).toBe(10);
    expect(loads()).toBe(2);
    expect(pending()).toBe(1);
    answer = snapshot(shots(6), 11);
    await finish();
    expect(live.shots).toHaveLength(6);
    expect(live.revision).toBe(11);
    expect(loads()).toBe(2);
  });

  it('fr_net_010_the_older_shot_message_appends_a_new_number', () => {
    const { live } = rig(() => snapshot(shots(1), 1));
    live.accept(snapshot(shots(1), 1));
    expect(live.applyShotMessage('shot', shot(1))).toBe(true);
    expect(live.applyShotMessage('shot', shot(1))).toBe(false);
    expect(live.shots.map((item) => item.number)).toEqual([1, 2]);
    expect(live.revision).toBe(1);
  });

  it('fr_net_010_a_message_without_a_revision_changes_nothing', () => {
    const { live } = rig(() => snapshot(shots(1), 1));
    live.accept(snapshot(shots(1), 1));
    expect(live.applyShotMessage('shot.created', shot(2))).toBe(false);
    expect(live.shots).toHaveLength(1);
  });
});
