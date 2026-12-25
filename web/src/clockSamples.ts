/** One ping/pong: station clock minus client clock, and the round trip (µs). */
export interface ClockSample {
  offset: number;
  rtt: number;
}

/** The newest samples that the client keeps, one for each 5 s. */
const KEPT = 8;
/** Two good clocks move apart by less than this in the time of the kept samples (µs). */
const DRIFT_US = 5_000;

/** The offset between the station clock and the client clock (FR-NET-005, docs/17 §3.8). */
export class ClockSamples {
  private samples: ClockSample[] = [];

  /** The sample with the shortest round trip, or null without a sample. */
  best(): ClockSample | null {
    return this.samples.reduce<ClockSample | null>(
      (best, sample) => (best === null || sample.rtt < best.rtt ? sample : best),
      null,
    );
  }

  /**
   * Adds a sample. The error of an offset is at most half of its round trip.
   * A larger difference shows that one of the clocks stopped, for example in
   * a sleep of the tablet. The older samples are then wrong and go away.
   */
  add(sample: ClockSample): void {
    const best = this.best();
    const limit = best && (best.rtt + sample.rtt) / 2 + DRIFT_US;
    if (best && limit !== null && Math.abs(sample.offset - best.offset) > limit) this.clear();
    this.samples = [...this.samples, sample].slice(-KEPT);
  }

  clear(): void {
    this.samples = [];
  }
}
