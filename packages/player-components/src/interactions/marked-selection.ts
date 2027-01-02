import { activates } from "./activation.js";
import { arrowed } from "./arrow-keys.js";
import { ChoiceSelection } from "./choice-selection.js";

/** An element that shows a choice, whose identifier its data names. */
type ShownChoice = HTMLElement | SVGElement;

/** The identifier of the choice that `shown` shows. */
function identifierOf(shown: ShownChoice): string {
  return shown.dataset["choiceIdentifier"] ?? "";
}

/**
 * The selection of choices that no control of the browser shows, the hottexts
 * of a passage and the hotspots of an image, which it makes radio buttons or
 * checkboxes.
 */
export class MarkedSelection extends ChoiceSelection {
  /**
   * Answers a key pressed on one of `choices`: the space bar and Enter
   * activate it, and an arrow key activates and focuses the next or the
   * previous radio button, or only focuses it while the interaction is
   * read-only.
   */
  key(event: KeyboardEvent, choices: readonly ShownChoice[]): void {
    const pressed = event.currentTarget as ShownChoice;
    const choice = activates(event)
      ? pressed
      : this.isOneOf
        ? arrowed(event, choices, pressed)
        : undefined;
    if (choice !== undefined) {
      this.activate(identifierOf(choice));
      choice.focus();
    }
  }

  /**
   * Gives each of `choices` its role, its state, and its place in the order of
   * focus, which holds every checkbox, and of radio buttons the selected one,
   * or the first. Each is marked `aria-disabled` while the interaction is
   * read-only, and one that the maximum refuses always, which `data-refused`
   * tells the styles. WAI-ARIA 1.2 has a checkbox say that it is read-only,
   * and the group of a radio button.
   */
  mark(choices: readonly ShownChoice[]): void {
    const { isOneOf, isFull } = this;
    const selected = new Set(this.selected);
    const isSelected = (choice: ShownChoice) =>
      selected.has(identifierOf(choice));
    const focusable = choices.find(isSelected) ?? choices[0];
    for (const choice of choices) {
      choice.role = isOneOf ? "radio" : "checkbox";
      choice.ariaChecked = String(isSelected(choice));
      choice.tabIndex = !isOneOf || choice === focusable ? 0 : -1;
      const isRefused = isFull && !isSelected(choice);
      choice.ariaDisabled = this.host.readOnly || isRefused ? "true" : null;
      choice.toggleAttribute("data-refused", isRefused);
      if (!isOneOf) {
        choice.ariaReadOnly = this.host.readOnly ? "true" : null;
      }
    }
  }
}
