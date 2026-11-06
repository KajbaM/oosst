/// <reference types="node" />
import type { Buffer } from 'node:buffer';

/** One aim sample of a binary `aim` batch (docs/17 §3.5.1). */
export interface AimFrameSample {
  seq: number;
  t_us: number;
  x_mm: number;
  y_mm: number;
}

/** Decodes a binary `aim` batch frame. Returns `null` for other frames. */
export function decodeAimFrame(payload: string | Buffer): AimFrameSample[] | null {
  if (typeof payload === 'string' || payload.length < 28 || payload[0] !== 0x01) return null;
  const count = payload.readUInt16LE(2);
  const first = Number(payload.readBigUInt64LE(4));
  const samples: AimFrameSample[] = [];
  for (let index = 0; index < count; index += 1) {
    const at = 28 + index * 20;
    samples.push({
      seq: first + index,
      t_us: Number(payload.readBigInt64LE(at)),
      x_mm: payload.readFloatLE(at + 8),
      y_mm: payload.readFloatLE(at + 12),
    });
  }
  return samples;
}

/** Parses a text frame as JSON. Returns `null` for binary frames and invalid JSON. */
export function jsonFrame(payload: string | Buffer): { type?: string; ch?: string; data?: unknown } | null {
  if (typeof payload !== 'string') return null;
  try {
    return JSON.parse(payload) as { type?: string; ch?: string; data?: unknown };
  } catch {
    return null;
  }
}
