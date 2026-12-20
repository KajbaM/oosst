/**
 * The mode of the station that served the page: `mode` of
 * `GET /api/v1/info` (FR-HUB-001, docs/17 §4.1). A failed request gives
 * `station`, so the normal UI shows its own connection error.
 */
export async function stationMode(): Promise<'station' | 'hub'> {
  try {
    const response = await fetch('/api/v1/info');
    if (!response.ok) return 'station';
    const info: unknown = await response.json();
    return typeof info === 'object' && info !== null && 'mode' in info && info.mode === 'hub'
      ? 'hub'
      : 'station';
  } catch {
    return 'station';
  }
}
