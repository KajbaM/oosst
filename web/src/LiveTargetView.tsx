import { memo, type ComponentProps } from 'react';
import { useLiveView } from './liveView';
import TargetView from './TargetView';

export type LiveTargetProps = Omit<ComponentProps<typeof TargetView>, 'trace' | 'live'>;

/**
 * The target view of the live trace, for the Live view and the Coach view.
 * It renders for each frame of the trace, and the page around it does not
 * (NFR-PERF-015).
 */
const LiveTargetView = memo(function LiveTargetView(props: LiveTargetProps) {
  const view = useLiveView();
  return <TargetView {...props} trace={view?.trace ?? null} live={view?.live ?? null} />;
});

export default LiveTargetView;
