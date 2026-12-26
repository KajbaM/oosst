import { describe, expect, it } from 'vitest';
import { addressOfView, viewFromAddress, type ViewName } from './viewAddress';

const VIEWS: ViewName[] = ['live', 'coach', 'settings', 'history', 'tools', 'diagnostics'];

describe('FR-UI-011 address of a view', () => {
  it('gives the same view back for the address of each view', () => {
    for (const view of VIEWS) {
      for (const search of ['', '?a=1']) {
        const url = new URL(addressOfView(view, search), 'http://station.local/coach#history');
        expect(viewFromAddress(url)).toBe(view);
        expect(url.search).toBe(search);
      }
    }
  });

  it('reads the links of a tool, a settings group and the Coach view', () => {
    expect(viewFromAddress({ pathname: '/', hash: '#tools/lens' })).toBe('tools');
    expect(viewFromAddress({ pathname: '/', hash: '#settings/sound' })).toBe('settings');
    expect(viewFromAddress({ pathname: '/coach', hash: '#settings/sound' })).toBe('settings');
    expect(viewFromAddress({ pathname: '/coach', hash: '' })).toBe('coach');
    expect(viewFromAddress({ pathname: '/live', hash: '#unknown' })).toBe('live');
  });
});
