// A generator of random numbers with a seed. The same seed gives the same
// numbers. The clock of the station is not the same in two runs, so a seed
// gives nearly the same test, not the same one.

export class Random {
  constructor(seed) {
    this.state = Number(seed) >>> 0;
  }

  /** A number from 0 to 1, without 1 (mulberry32). */
  next() {
    this.state = (this.state + 0x6d2b79f5) >>> 0;
    let t = this.state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
  }

  /** An integer from 0 to `limit - 1`. */
  below(limit) {
    return Math.floor(this.next() * limit);
  }

  /** True with the given probability. */
  chance(probability) {
    return this.next() < probability;
  }

  pick(list) {
    return list[this.below(list.length)];
  }

  /** A position on the target in mm, with two decimals. */
  millimetres(limit) {
    return Math.round((this.next() * 2 - 1) * limit * 100) / 100;
  }

  /** A second generator with its own sequence, for a part that runs at the same time. */
  fork(number) {
    // The first numbers of the new sequence depend on all bits of the seed.
    // Without this step, the parts of two nearby seeds could be equal.
    const mixed = new Random(Math.imul(this.state, 0x9e3779b1) + number);
    return new Random(mixed.next() * 2 ** 32);
  }
}
