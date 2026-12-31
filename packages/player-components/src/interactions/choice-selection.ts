/**
 * What the interactions whose choices the candidate selects share, the
 * choice, the hottext, and the hotspot interaction. Where `max-choices` is 1,
 * each choice is a radio button, and the next selected replaces the last,
 * whatever the cardinality of the response (INT-130). Otherwise each is a
 * checkbox, and one more than the maximum is refused with its message.
 */

import { responseOf, valuesOf } from "../content/response-values.js";
import type { InteractionElement } from "./interaction-element.js";

/**
 * The most choices, or points, that the interaction of `host` takes, 0 for no
 * limit: its `max-choices`, or `byDefault` where it declares none, and never
 * more than one where its response holds one value.
 */
export function mostOf(
  { declaration, interaction }: InteractionElement,
  byDefault: number,
): number {
  return declaration?.cardinality === "multiple"
    ? Number(interaction.getAttribute("max-choices") ?? byDefault)
    : 1;
}

/**
 * The most choices, or hotspots, that `interaction`, an order, takes, 0 for all
 * of them: its `max-choices`, which counts beside `min-choices` alone.
 */
export function mostOrdered(interaction: Element): number {
  return interaction.hasAttribute("min-choices")
    ? Number(interaction.getAttribute("max-choices") ?? "0")
    : 0;
}

/** Whether `selected` holds as many choices as `most`, 0 for no limit. */
export function isFull(selected: readonly string[], most: number): boolean {
  return most > 0 && selected.length >= most;
}

/**
 * The choices `selected` with `identifier` added last, or taken out where it is
 * one of them; `undefined` where it would be one more than `most`.
 */
export function toggled(
  selected: readonly string[],
  identifier: string,
  most: number,
): string[] | undefined {
  if (selected.includes(identifier)) {
    return selected.filter((choice) => choice !== identifier);
  }
  return isFull(selected, most) ? undefined : [...selected, identifier];
}

/** The selection of a component's choices, which its response holds. */
export class ChoiceSelection {
  protected readonly host: InteractionElement;

  constructor(host: InteractionElement) {
    this.host = host;
  }

  /** Whether one choice is selected of all, and not several. */
  get isOneOf(): boolean {
    return this.#most === 1;
  }

  /** The identifiers of the selected choices. */
  get selected(): readonly string[] {
    return valuesOf(this.host.response, "identifier").map(String);
  }

  /** Whether a further choice is refused until a selected one is cleared. */
  get isFull(): boolean {
    return !this.isOneOf && isFull(this.selected, this.#most);
  }

  /**
   * Selects `identifier` in place of the choice selected, or, where several
   * are, selects or clears it, unless the interaction is read-only.
   */
  activate(identifier: string): void {
    if (this.host.readOnly) {
      return;
    }
    const selected = this.isOneOf
      ? [identifier]
      : toggled(this.selected, identifier, this.#most);
    if (selected === undefined) {
      this.host.refuse("max_choices");
    } else {
      this.host.respond(
        responseOf(
          selected,
          "identifier",
          this.host.declaration?.cardinality ?? "single",
        ),
      );
    }
  }

  /** The most choices selected, one by default as the QTI 3.0.1 XSD has it. */
  get #most(): number {
    return mostOf(this.host, 1);
  }
}
