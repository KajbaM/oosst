/** One decimal comma and no point: `4,5`, or the comma key alone. */
const DECIMAL_COMMA = /^[^,.]*,[^,.]*$/;

/**
 * Puts a decimal point in a number field for each decimal comma that the
 * user types or pastes (NFR-USA-011). Without it, a browser with English
 * texts drops the comma without a message: `4,5` gives 45. Each browser
 * accepts the point, also one that shows a comma.
 *
 * The browser sends no `beforeinput` with the dropped comma in WebKit, so
 * `keydown` has the key. The keyboard of a phone can send only
 * `beforeinput`.
 */
export function acceptDecimalComma(page: Document): void {
  const put = (event: Event, text: string | null | undefined) => {
    const field = event.target;
    if (!(field instanceof HTMLInputElement) || field.type !== 'number' || field.readOnly) return;
    if (!text || !DECIMAL_COMMA.test(text)) return;
    event.preventDefault();
    // The only insertion that keeps the selection, the undo steps and the
    // `input` event of the field.
    page.execCommand('insertText', false, text.trim().replace(',', '.'));
  };
  page.addEventListener(
    'keydown',
    (event) => {
      if (!event.ctrlKey && !event.altKey && !event.metaKey) put(event, event.key);
    },
    true,
  );
  page.addEventListener('beforeinput', (event) => put(event, event.data), true);
  page.addEventListener('paste', (event) => put(event, event.clipboardData?.getData('text')), true);
}

/**
 * Lets the wheel scroll the page also over the number field that has the
 * focus (NFR-USA-012). Chromium changes the value of such a field and does
 * not scroll, so a user who wants to scroll changes a setting. The field
 * loses the focus, and the typed value applies as with the Tab key.
 */
export function keepValueOnWheel(page: Document): void {
  page.addEventListener(
    'wheel',
    (event) => {
      const field = event.target;
      if (field instanceof HTMLInputElement && field.type === 'number' && field === page.activeElement)
        field.blur();
    },
    { capture: true, passive: true },
  );
}
