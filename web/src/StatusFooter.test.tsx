import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import StatusFooter from './StatusFooter';
import type { StationStatus } from './stationStatus';
import type { Snapshot } from './types';

declare global {
  // React's act() environment flag for non-RTL tests.
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

const status = {
  doc: null,
  samples: [],
  settings: null,
  thresholds: { latency_warn_ms: 60 },
} as unknown as StationStatus;

describe('FR-UI-001 input text of the footer', () => {
  let container: HTMLDivElement;
  let root: Root;
  const footer = (session_id: string | null, input_mode: string): string => {
    const snapshot = { session_id, input_mode, shots: [], sound_events: [] } as unknown as Snapshot;
    act(() =>
      root.render(
        <StatusFooter
          connected
          streamStatus={null}
          snapshot={snapshot}
          status={status}
          traceTrackingPct={null}
          tracePoints={0}
        />,
      ),
    );
    return container.textContent;
  };

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    container = document.createElement('div');
    document.body.append(container);
    root = createRoot(container);
  });
  afterEach(() => {
    act(() => root.unmount());
    container.remove();
  });

  it('names the input of a session', () => {
    expect(footer('s1', 'camera')).toContain('CAMERA · LIVE AIM');
    expect(footer('s1', 'simulator')).toContain('SIMULATED AIM TRACE');
  });

  it('names no input without a session', () => {
    const text = footer(null, 'simulator');
    expect(text).toContain('STREAMING');
    expect(text).not.toContain('SIMULATED AIM TRACE');
    expect(text).not.toContain('CAMERA · LIVE AIM');
  });
});
