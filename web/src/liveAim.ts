import type { WireEvent } from './types';

/** The part of the wasm `LiveTrace` that takes live aim samples. */
export interface AimSink {
  push_sample_flags(x_mm: number, y_mm: number, t_us: number, seq: number, flags: number): void;
}

/** The part of the wasm `LiveTrace` that removes a retracted sample. */
export interface RetractSink {
  retract_sample(seq: number): boolean;
}

/**
 * Pushes one live `aim` message into the trace with its flags (docs/17
 * §3.5.1). The core reads the flag `INTERP_JOIN` and marks the join to the
 * previous sample as interpolated, so the view draws it dashed (FR-DET-010).
 * Returns false when the message has no sample time or seq.
 */
export function pushAim(trace: AimSink, event: WireEvent): boolean {
  if (typeof event.data !== 'object' || event.data === null) return false;
  if (typeof event.t_us !== 'number' || typeof event.seq !== 'number') return false;
  const { x_mm, y_mm, flags } = event.data as { x_mm?: unknown; y_mm?: unknown; flags?: unknown };
  if (typeof x_mm !== 'number' || typeof y_mm !== 'number') return false;
  trace.push_sample_flags(x_mm, y_mm, event.t_us, event.seq, typeof flags === 'number' ? flags : 0);
  return true;
}

/**
 * Removes a provisional sample that the station reclassified as a spike
 * (`aim.retract {seq, t_us}`, docs/17 §3.3, FR-DET-009). Only a client
 * without `spike_delay` receives the message. Returns true when the trace
 * held the sample and removed it.
 */
export function retractAim(trace: RetractSink, event: WireEvent): boolean {
  if (event.type !== 'aim.retract') return false;
  if (typeof event.data !== 'object' || event.data === null) return false;
  const { seq } = event.data as { seq?: unknown };
  return typeof seq === 'number' && trace.retract_sample(seq);
}
