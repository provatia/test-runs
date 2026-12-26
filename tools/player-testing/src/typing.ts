/** Typing into a field without the browser's keyboard. */

/** Types `text` at the end of `field`, each character as a key of the keyboard does. */
export function typeText(
  field: HTMLInputElement | HTMLTextAreaElement,
  text: string,
): void {
  for (const character of text) {
    field.value += character;
    field.dispatchEvent(
      new InputEvent("input", {
        inputType: "insertText",
        data: character,
        bubbles: true,
        composed: true,
      }),
    );
  }
}
