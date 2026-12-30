import { RETRY_MS } from '../useLoad';

/**
 * The mode of the station that served the page: `mode` of
 * `GET /api/v1/info` (FR-HUB-001, docs/17 §4.1). The page of a hub and the
 * page of a station are different, so a failed request starts again
 * (NFR-USA-010). `waiting` runs after each failed request.
 */
export async function stationMode(waiting: () => void): Promise<'station' | 'hub'> {
  for (;;) {
    try {
      const response = await fetch('/api/v1/info');
      if (response.ok) {
        const info: unknown = await response.json();
        return typeof info === 'object' && info !== null && 'mode' in info && info.mode === 'hub'
          ? 'hub'
          : 'station';
      }
    } catch {
      // No connection, or an answer that broke off.
    }
    waiting();
    await new Promise((resolve) => setTimeout(resolve, RETRY_MS));
  }
}
