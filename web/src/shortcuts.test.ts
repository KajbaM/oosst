import { describe, expect, it, vi } from 'vitest';
import {
  SHORTCUTS,
  actionFor,
  comboFromEvent,
  defaultBindings,
  resolveBindings,
  toggleFullscreen,
  type FullscreenDocument,
} from './shortcuts';

const key = (name: string) => ({
  key: name,
  code: name,
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  shiftKey: false,
});

function fakeDocument(fullscreen: boolean) {
  const requestFullscreen = vi.fn(() => Promise.resolve());
  const exitFullscreen = vi.fn(() => Promise.resolve());
  const document: FullscreenDocument = {
    fullscreenElement: fullscreen ? ({} as Element) : null,
    documentElement: { requestFullscreen },
    exitFullscreen,
  };
  return { document, requestFullscreen, exitFullscreen };
}

describe('FR-UI-003 full-screen shortcut', () => {
  it('fr_ui_003_f11_is_the_default_full_screen_key', () => {
    const shortcut = SHORTCUTS.find((item) => item.action === 'fullscreen');
    expect(shortcut).toMatchObject({ group: 'View', label: 'Full screen', keys: ['F11'] });
    expect(defaultBindings().fullscreen).toEqual(['F11']);
    expect(comboFromEvent(key('F11'))).toBe('F11');
    expect(actionFor(defaultBindings(), 'F11')).toBe('fullscreen');
  });

  it('fr_ui_003_full_screen_key_can_change', () => {
    const bindings = resolveBindings({ fullscreen: ['Alt+F'] });
    expect(actionFor(bindings, 'Alt+F')).toBe('fullscreen');
    expect(actionFor(bindings, 'F11')).toBeNull();
  });

  it('fr_ui_003_ctrl_p_opens_the_pdf_report', () => {
    expect(actionFor(defaultBindings(), 'Ctrl+P')).toBe('print_report');
  });

  it('fr_ui_003_toggle_enters_and_leaves_full_screen', async () => {
    const off = fakeDocument(false);
    await toggleFullscreen(off.document);
    expect(off.requestFullscreen).toHaveBeenCalledTimes(1);
    expect(off.exitFullscreen).not.toHaveBeenCalled();

    const on = fakeDocument(true);
    await toggleFullscreen(on.document);
    expect(on.exitFullscreen).toHaveBeenCalledTimes(1);
    expect(on.requestFullscreen).not.toHaveBeenCalled();
  });

  it('fr_ui_003_toggle_reports_a_refusal', async () => {
    const off = fakeDocument(false);
    off.requestFullscreen.mockImplementation(() => Promise.reject(new Error('denied')));
    await expect(toggleFullscreen(off.document)).rejects.toThrow('denied');
  });
});
