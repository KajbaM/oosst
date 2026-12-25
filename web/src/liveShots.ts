/**
 * The full shot list of the live session on the client (FR-NET-010,
 * docs/17 §3.4, design D4 of the OpenSpec change `state-recent-shots`).
 *
 * A `state` message has only the last shots (`shots_offset` tells how many
 * it leaves out). This module keeps the full list: it applies each `shot.*`
 * message with the next `shots_revision`, and it loads the full list from
 * `GET /api/v1/session` when a message is missing. It has no React code.
 */
import type { Shot, Snapshot } from './types';

/** The data of a `shot.created` or `shot.updated` message. */
type ShotRecord = Shot & { shots_revision?: number; index?: number };

export interface LiveShotsOptions {
  /** Gets the full session snapshot (`GET /api/v1/session`). */
  load: () => Promise<Snapshot>;
  /** Receives each loaded snapshot. The caller gives it to `accept`. */
  loaded: (snapshot: Snapshot) => void;
  /** Receives a failed load. */
  failed?: (reason: unknown) => void;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function isShotRecord(value: unknown): value is ShotRecord {
  return (
    isObject(value) &&
    typeof value.id === 'number' &&
    typeof value.number === 'number' &&
    'score_tenths' in value
  );
}

export class LiveShots {
  private sessionId: string | null | undefined = undefined;
  private revisionValue = 0;
  private list: Shot[] = [];
  /** True while the list is not known to be complete and correct. */
  private stale = false;
  private loading = false;
  /** A gap or a new request during a load needs one more load after it. */
  private again = false;
  /** The highest revision of a `shot.*` message while the list is stale. */
  private seen = 0;

  constructor(private readonly options: LiveShotsOptions) {}

  get shots(): Shot[] {
    return this.list;
  }

  get revision(): number {
    return this.revisionValue;
  }

  /** True while a load runs. */
  get busy(): boolean {
    return this.loading;
  }

  /**
   * Takes a session snapshot (a `state` message, the `welcome` snapshot, a
   * `snapshot` reply or a REST response) and returns the full shot list.
   */
  accept(next: Snapshot): Shot[] {
    const offset = next.shots_offset ?? 0;
    const revision = next.shots_revision ?? 0;
    const complete = offset === 0;
    if (next.session_id !== this.sessionId) {
      this.sessionId = next.session_id;
      if (complete) return this.replace(next.shots, revision);
      this.list = [];
      this.revisionValue = 0;
      this.requestLoad();
      return this.list;
    }
    if (complete && revision >= this.revisionValue) return this.replace(next.shots, revision);
    if (this.stale) {
      this.requestLoad();
      return this.list;
    }
    if (revision === this.revisionValue) {
      if (this.list.length < offset) {
        this.requestLoad();
        return this.list;
      }
      this.list = keepEqual(this.list, [...this.list.slice(0, offset), ...next.shots]);
    } else if (revision > this.revisionValue) {
      this.requestLoad();
    }
    // A lower revision: a message from before a load. Keep the list.
    return this.list;
  }

  /**
   * Applies a `shot.created`, `shot.updated` or `shot.metrics_patch`
   * message. Returns true when the list changed.
   */
  applyShotMessage(type: string, data: unknown): boolean {
    if (type === 'shot') return this.legacy(data);
    if (!isObject(data) || typeof data.shots_revision !== 'number') return false;
    const revision = data.shots_revision;
    if (this.stale) {
      // The load result must be at least this new (see `replace`).
      this.seen = Math.max(this.seen, revision);
      if (!this.loading) this.requestLoad();
      return false;
    }
    if (revision <= this.revisionValue) return false;
    if (revision > this.revisionValue + 1) {
      this.requestLoad();
      return false;
    }
    if (type === 'shot.created' && isShotRecord(data)) this.created(data);
    else if (type === 'shot.updated' && isShotRecord(data)) this.updated(data);
    else if (type === 'shot.metrics_patch' && isObject(data.metrics)) this.patched(data.metrics);
    else return false;
    this.revisionValue = revision;
    return true;
  }

  /**
   * `shot`: the older name of `shot.created`, without a revision. The shot
   * goes at the end when no shot has its number (the rule before FR-NET-010).
   */
  private legacy(data: unknown): boolean {
    if (!isObject(data) || typeof data.number !== 'number' || !('score_tenths' in data)) return false;
    const shot = data as unknown as Shot;
    if (this.list.some((existing) => existing.number === shot.number)) return false;
    this.list = [...this.list, shot];
    return true;
  }

  /** A `gap` on the `shot` or the `state` channel. */
  gap(channel: string | undefined): void {
    if (channel === undefined || channel === 'shot' || channel === 'state') this.requestLoad();
  }

  private replace(shots: Shot[], revision: number): Shot[] {
    this.list = keepEqual(this.list, [...shots]);
    this.revisionValue = revision;
    this.stale = false;
    // A `shot.*` message newer than this list came during the load.
    const newer = this.seen > revision;
    this.seen = 0;
    if (newer) this.requestLoad();
    return this.list;
  }

  private created(data: ShotRecord): void {
    const shot = record(data);
    const at = this.list.findIndex((existing) => existing.id === shot.id);
    if (at >= 0) {
      this.list = this.list.map((existing, index) => (index === at ? shot : existing));
      return;
    }
    const index = Math.min(Math.max(data.index ?? this.list.length, 0), this.list.length);
    this.list = [...this.list.slice(0, index), shot, ...this.list.slice(index)];
  }

  /** By shot `id`: a late shot changes the numbers of the later shots. */
  private updated(data: ShotRecord): void {
    const shot = record(data);
    this.list = this.list.map((existing) => (existing.id === shot.id ? shot : existing));
  }

  /** `metrics` of `shot.metrics_patch`: values by metric and shot id. */
  private patched(metrics: Record<string, unknown>): void {
    const byId = new Map<number, Record<string, unknown>>();
    for (const [key, values] of Object.entries(metrics)) {
      if (!isObject(values)) continue;
      for (const [id, value] of Object.entries(values)) {
        const changes = byId.get(Number(id)) ?? {};
        changes[key] = value;
        byId.set(Number(id), changes);
      }
    }
    this.list = this.list.map((shot) => {
      const changes = shot.id === undefined ? undefined : byId.get(shot.id);
      return changes ? { ...shot, metrics: { ...(shot.metrics ?? {}), ...changes } } : shot;
    });
  }

  /** One load at a time; a request during a load gives one more load. */
  private requestLoad(): void {
    this.stale = true;
    if (this.loading) {
      this.again = true;
      return;
    }
    this.loading = true;
    this.again = false;
    this.options
      .load()
      .then((snapshot) => {
        this.loading = false;
        this.options.loaded(snapshot);
      })
      .catch((reason: unknown) => {
        this.loading = false;
        this.options.failed?.(reason);
      })
      .finally(() => {
        if (this.again && !this.loading) {
          this.again = false;
          this.requestLoad();
        }
      });
  }
}

/**
 * The list `next`, with the objects of `current` for the equal shots, or
 * `current` when all shots are equal. Each `state` message has the last
 * shots again. The same objects tell the views that nothing changed, so
 * they do not calculate the statistics again (NFR-PERF-015).
 */
function keepEqual(current: Shot[], next: Shot[]): Shot[] {
  const list = next.map((shot, index) => {
    const old = current[index];
    return old === shot || (old && JSON.stringify(old) === JSON.stringify(shot)) ? old : shot;
  });
  const same = list.length === current.length && list.every((shot, index) => shot === current[index]);
  return same ? current : list;
}

/** The shot record of a message without the message fields. */
function record(data: ShotRecord): Shot {
  const { shots_revision: _revision, index: _index, ...shot } = data;
  return shot;
}
