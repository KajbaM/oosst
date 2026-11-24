import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { gzipSync } from 'node:zlib';
import { describe, expect, it } from 'vitest';

/** NFR-PERF-008 (docs/05): the WASM core bundle is at most 1.5 MB with gzip. */
describe('NFR-PERF-008 WASM bundle size', () => {
  it('nfr_perf_008 the gzip size of the WASM core is at most 1.5 MB', () => {
    const wasm = readFileSync(resolve(__dirname, '../pkg/oosst_wasm_bg.wasm'));
    const gzip = gzipSync(wasm, { level: 9 }).length;
    expect(gzip).toBeGreaterThan(0);
    expect(gzip).toBeLessThanOrEqual(1.5 * 1024 * 1024);
  });
});
