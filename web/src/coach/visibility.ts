import { useEffect, useState, type RefObject } from 'react';

/**
 * Whether the element is on screen and the page is visible (docs/13
 * §5.2). The Coach camera panel streams and the live graphs panel draws
 * only while this is true (FR-COACH-002, FR-COACH-004). A hidden panel is
 * not mounted, and leaving the Coach view unmounts each panel.
 */
export function useOnScreen(ref: RefObject<Element | null>): boolean {
  const [intersecting, setIntersecting] = useState(false);
  const [pageVisible, setPageVisible] = useState(() => document.visibilityState !== 'hidden');
  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const observer = new IntersectionObserver((entries) => {
      const entry = entries[entries.length - 1];
      if (entry) setIntersecting(entry.isIntersecting);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [ref]);
  useEffect(() => {
    const changed = () => setPageVisible(document.visibilityState !== 'hidden');
    document.addEventListener('visibilitychange', changed);
    return () => document.removeEventListener('visibilitychange', changed);
  }, []);
  return intersecting && pageVisible;
}
