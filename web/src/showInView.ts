/**
 * Scrolls a message into view, also as the `ref` of a new message. The actions of a dialog stay
 * in view while its fields scroll, so the message can start out of view.
 */
export function showInView(element: HTMLElement | null) {
  element?.scrollIntoView?.({ block: 'nearest' });
}
