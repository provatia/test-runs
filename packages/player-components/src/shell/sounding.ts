/**
 * Whether media plays beneath `root`, or an interaction there records the
 * candidate or is about to, in the components there too: a screen reader that
 * spoke now would speak over what may be heard once, or into the answer. Media that lacks its next moment, as
 * without a connection, is silent, and media that repeats itself has no end to
 * wait for.
 */
export function isSounding(root: ParentNode): boolean {
  return Array.from(root.querySelectorAll("*")).some((element) =>
    element instanceof HTMLMediaElement
      ? !element.paused &&
        !element.loop &&
        element.readyState > HTMLMediaElement.HAVE_CURRENT_DATA
      : (element as { needsSilence?: unknown }).needsSilence === true ||
        (element.shadowRoot !== null && isSounding(element.shadowRoot)),
  );
}
