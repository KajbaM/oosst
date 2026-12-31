import { LiveShots } from '../liveShots';
import type { Snapshot, WireEvent } from '../types';
import { RETRY_MS } from '../useLoad';
import { applyLaneEvent, emptyLane, type LaneState } from './hubModel';

export interface LaneFeedOptions {
  /** Gets the session of the lane with all its shots. */
  load: () => Promise<Snapshot>;
  /** The state changed. */
  changed: () => void;
  /** The client clock, ms. */
  now?: () => number;
}

function isSnapshot(value: unknown): value is Snapshot {
  return typeof value === 'object' && value !== null && 'shots' in value && Array.isArray(value.shots);
}

/**
 * The live state of one lane from the messages of its relay. A `state`
 * message has only the last 20 shots (FR-NET-010), and the ranking needs all
 * shots (FR-HUB-009), so this keeps the full list as the Live view does.
 */
export class LaneFeed {
  private lane = emptyLane();
  private stopped = false;
  private readonly list: LiveShots;

  constructor(private readonly options: LaneFeedOptions) {
    this.list = new LiveShots({
      load: options.load,
      loaded: (snapshot) => {
        // The lane can have another session now: its next `state` asks again.
        if (!this.stopped && snapshot.session_id === this.lane.sessionId)
          this.keep(this.list.accept(snapshot));
      },
      // The missing shots come with a later try, also without a new message.
      failed: () =>
        setTimeout(() => {
          if (!this.stopped) this.list.gap(undefined);
        }, RETRY_MS),
    });
  }

  get state(): LaneState {
    return this.lane;
  }

  accept(event: WireEvent): void {
    this.lane = applyLaneEvent(this.lane, event, (this.options.now ?? (() => performance.now()))());
    if (event.type === 'gap') this.list.gap(event.ch);
    else if (event.type === 'state' && isSnapshot(event.data)) this.keep(this.list.accept(event.data));
    else if (event.type.startsWith('shot') && this.list.applyShotMessage(event.type, event.data))
      this.keep(this.list.shots);
    this.options.changed();
  }

  stop(): void {
    this.stopped = true;
  }

  private keep(shots: LaneState['shots']): void {
    if (shots === this.lane.shots) return;
    this.lane = { ...this.lane, shots };
    this.options.changed();
  }
}
