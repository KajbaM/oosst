import { useEffect, useState, type RefObject } from 'react';

/**
 * The full-screen state of an element. `toggle` is `null` when the browser
 * cannot show an element on the full screen, for example on a phone.
 */
export function useFullscreen(element: RefObject<HTMLElement | null>): {
  active: boolean;
  toggle: (() => void) | null;
} {
  const [active, setActive] = useState(false);
  useEffect(() => {
    const update = () =>
      setActive(element.current !== null && document.fullscreenElement === element.current);
    document.addEventListener('fullscreenchange', update);
    return () => document.removeEventListener('fullscreenchange', update);
  }, [element]);
  if (!document.fullscreenEnabled) return { active: false, toggle: null };
  return {
    active,
    toggle: () => {
      // A refused request changes nothing: the page stays as it is.
      const request = active ? document.exitFullscreen() : element.current?.requestFullscreen();
      request?.catch(() => undefined);
    },
  };
}
