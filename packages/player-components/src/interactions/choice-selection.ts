/**
 * What the interactions whose choices the candidate selects share, the
 * choice, the hottext, and the hotspot interaction: one choice to select is
 * a radio button of a group whose focus moves with the arrow keys, several
 * are checkboxes, each in the order of focus, and once `max-choices` are
 * selected the others are marked `aria-disabled` and refuse activation,
 * which the component tells with the message of the maximum.
 */

import { responseOf, valuesOf } from "../content/response-values.js";
import { activates, isShortcut } from "./activation.js";
import type { InteractionElement } from "./interaction-element.js";

/** How the choices of an interaction are selected. */
interface SelectionRules {
  /** Whether several choices may be selected. */
  readonly allowsMultiple: boolean;
  /** The most choices selected, 0 for no limit, when several may be. */
  readonly maxChoices: number;
}

/**
 * The rules of `interaction`, bound to a response of `cardinality`, whose
 * `max-choices` the QTI 3.0.1 XSD defaults to 1 for the choice, the
 * hottext, and the hotspot interaction.
 */
export function selectionRules(
  interaction: Element,
  cardinality: string | undefined,
): SelectionRules {
  return {
    allowsMultiple: cardinality === "multiple",
    maxChoices: Number(interaction.getAttribute("max-choices") ?? "1"),
  };
}

/** Whether as many choices of `selected` are selected as `rules` allow. */
export function isSelectionFull(
  selected: readonly string[],
  rules: SelectionRules,
): boolean {
  return (
    rules.allowsMultiple &&
    rules.maxChoices > 0 &&
    selected.length >= rules.maxChoices
  );
}

/**
 * The choices selected once the candidate activates `identifier`: it alone
 * when one may be selected; otherwise the others with it added, or taken
 * out when selected; and `undefined` when adding it would select more than
 * `max-choices`.
 */
export function selectionAfter(
  selected: readonly string[],
  identifier: string,
  rules: SelectionRules,
): string[] | undefined {
  if (!rules.allowsMultiple) {
    return [identifier];
  }
  if (selected.includes(identifier)) {
    return selected.filter((choice) => choice !== identifier);
  }
  return isSelectionFull(selected, rules)
    ? undefined
    : [...selected, identifier];
}

/**
 * The selection of a component's choices, under its interaction's rules:
 * the identifiers its response holds, and the response once the candidate
 * activates a choice.
 */
export class ChoiceSelection {
  readonly #host: InteractionElement;

  constructor(host: InteractionElement) {
    this.#host = host;
  }

  /** How the choices are selected. */
  get rules(): SelectionRules {
    return selectionRules(
      this.#host.interaction,
      this.#host.declaration?.cardinality,
    );
  }

  /** The identifiers of the selected choices. */
  get selected(): readonly string[] {
    return valuesOf(this.#host.response, "identifier").map(String);
  }

  /**
   * Selects `identifier`, or clears it, as {@link selectionAfter} does,
   * unless the interaction is read-only; one more than `max-choices`
   * allows is refused with the message of the maximum.
   */
  activate(identifier: string): void {
    if (this.#host.readOnly) {
      return;
    }
    const rules = this.rules;
    const selected = selectionAfter(this.selected, identifier, rules);
    if (selected === undefined) {
      this.#host.refuse("max_choices");
    } else {
      this.#host.respond(
        responseOf(
          selected,
          "identifier",
          rules.allowsMultiple ? "multiple" : "single",
        ),
      );
    }
  }
}

/**
 * Marks each of `choices`, by its identifier, as the role, the state, and
 * the order of focus of a selectable choice: the selected radio button, or
 * the first, alone in the order of focus, and every checkbox in it, each
 * checkbox `aria-readonly` where `isReadOnly`, as WAI-ARIA 1.2 allows a
 * checkbox and not a radio button, whose group carries it and which keeps
 * what content declares.
 */
export function markSelection(
  choices: readonly (readonly [Element, string])[],
  selected: readonly string[],
  rules: SelectionRules,
  isReadOnly: boolean,
): void {
  const chosen = new Set(selected);
  const focusable = rules.allowsMultiple
    ? undefined
    : (choices.find(([, identifier]) => chosen.has(identifier)) ??
        choices[0])?.[0];
  const isFull = isSelectionFull(selected, rules);
  for (const [element, identifier] of choices) {
    const isSelected = chosen.has(identifier);
    element.setAttribute("role", rules.allowsMultiple ? "checkbox" : "radio");
    element.setAttribute("aria-checked", String(isSelected));
    element.setAttribute(
      "tabindex",
      focusable === undefined || element === focusable ? "0" : "-1",
    );
    if (isFull && !isSelected) {
      element.setAttribute("aria-disabled", "true");
    } else {
      element.removeAttribute("aria-disabled");
    }
    if (!rules.allowsMultiple) {
      continue;
    }
    if (isReadOnly) {
      element.setAttribute("aria-readonly", "true");
    } else {
      element.removeAttribute("aria-readonly");
    }
  }
}

/**
 * The place of the choice that the key `event` pressed on the choice at
 * `index`, of `count`, activates: that choice for the space bar and Enter,
 * and, among radio buttons, the next or the previous for an arrow key,
 * which the component also focuses; `undefined` for any other key. The
 * key's default action is prevented where it activates a choice.
 */
export function keyedChoice(
  event: KeyboardEvent,
  index: number,
  count: number,
  rules: SelectionRules,
): number | undefined {
  if (activates(event)) {
    return index;
  }
  const step =
    rules.allowsMultiple || isShortcut(event)
      ? undefined
      : { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
  if (step === undefined) {
    return undefined;
  }
  event.preventDefault();
  return (index + step + count) % count;
}
