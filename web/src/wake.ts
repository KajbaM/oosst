/**
 * Tells when the page can have lost time (FR-NET-013): the device slept, the
 * browser stopped a page in the background, or the network came back.
 * `wake` runs when the page is visible again or the browser is online again.
 * `hide` runs when the page is hidden. Returns the function that ends the watch.
 */
export function watchWake(wake: () => void, hide: () => void): () => void {
  const visibility = () => (document.visibilityState === 'hidden' ? hide() : wake());
  document.addEventListener('visibilitychange', visibility);
  // The browser took a complete page from its cache, with its old state.
  const shown = (event: PageTransitionEvent) => event.persisted && wake();
  window.addEventListener('pageshow', shown);
  window.addEventListener('online', wake);
  return () => {
    document.removeEventListener('visibilitychange', visibility);
    window.removeEventListener('pageshow', shown);
    window.removeEventListener('online', wake);
  };
}
