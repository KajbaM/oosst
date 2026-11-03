export function peakDbfs(samples: Float32Array): number {
  let peak = 0;
  for (const sample of samples) {
    if (Number.isFinite(sample)) peak = Math.max(peak, Math.abs(sample));
  }
  if (peak === 0) return -120;
  return Math.max(-120, 20 * Math.log10(peak));
}
