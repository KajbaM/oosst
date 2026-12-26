import { useCallback, useEffect, useState } from 'react';
import { isSettingsHash } from './settingsGroups';
import { toolFromHash } from './tools/toolsModel';

export type ViewName = 'live' | 'coach' | 'settings' | 'history' | 'tools' | 'diagnostics';

type Address = Pick<Location, 'pathname' | 'search' | 'hash'>;

/**
 * The view of a page address (FR-UI-011, docs/13 §2): `#tools/<id>`,
 * `#settings/<group>`, `#history` and `#diagnostics`. Without such a hash,
 * `/coach` is the Coach view (docs/17 §1) and each other path is Live.
 */
export function viewFromAddress({ pathname, hash }: Pick<Address, 'pathname' | 'hash'>): ViewName {
  if (toolFromHash(hash)) return 'tools';
  if (isSettingsHash(hash)) return 'settings';
  if (hash === '#history') return 'history';
  if (hash === '#diagnostics') return 'diagnostics';
  return pathname === '/coach' ? 'coach' : 'live';
}

/**
 * The address of a view. The Tools and the Settings view then write the
 * selected tool or group into the hash.
 */
export function addressOfView(view: ViewName, search = ''): string {
  if (view === 'live') return `/${search}`;
  if (view === 'coach') return `/coach${search}`;
  return `/${search}#${view === 'tools' ? 'tools/reduced' : view}`;
}

/**
 * The view that the page shows. Each change of the view adds an entry to
 * the browser history, so the Back button returns to the view before, and
 * a reload shows the same view (FR-UI-011). A link with the hash of a view
 * opens that view.
 */
export function useViewAddress(): [ViewName, (view: ViewName) => void] {
  const [view, setView] = useState<ViewName>(() => viewFromAddress(window.location));
  useEffect(() => {
    const follow = () => setView(viewFromAddress(window.location));
    window.addEventListener('popstate', follow);
    window.addEventListener('hashchange', follow);
    // The address can change after the first render and before these listeners.
    follow();
    return () => {
      window.removeEventListener('popstate', follow);
      window.removeEventListener('hashchange', follow);
    };
  }, []);
  const open = useCallback((next: ViewName) => {
    if (viewFromAddress(window.location) !== next)
      window.history.pushState(null, '', addressOfView(next, window.location.search));
    setView(next);
  }, []);
  return [view, open];
}
