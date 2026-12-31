import type { QtiValue } from "@provatia/kernel-client";

import { responseOf, valuesOf } from "../content/response-values.js";
import type { InteractionElement, Refusal } from "./interaction-element.js";
import { choiceName } from "./text-alternative.js";

/** A choice that takes part in associations, as its QTI element declares it. */
export interface Associable {
  readonly element: Element;
  readonly identifier: string;
  /** What a message calls it, asked late: what names a formula loads later. */
  readonly name: () => string;
  /** The most associations it takes part in, 0 for no limit. */
  readonly matchMax: number;
  /** The identifiers it may be associated with, where it names any. */
  readonly matchGroup: readonly string[] | undefined;
}

/** A pair of choice identifiers, from a source to a target where directed. */
export type Pair = readonly [string, string];

/** What an interaction allows of its associations. */
interface AssociationRules {
  /** The base type and the cardinality of the response that holds them. */
  readonly type: "pair" | "directedPair";
  readonly cardinality: "single" | "multiple";
  /** The most associations, 0 for no limit. */
  readonly most: number;
}

/** `element`, a choice of `host` that messages call `name`, as an associable. */
export function associable(
  host: InteractionElement,
  element: Element,
  name = () => choiceName(element, host),
): Associable {
  return {
    element,
    identifier: element.getAttribute("identifier") ?? "",
    name,
    matchMax: Number(element.getAttribute("match-max") ?? "0"),
    matchGroup: element.getAttribute("match-group")?.trim().split(/\s+/),
  };
}

/** Whether the match group of `choice`, if it has one, names `other` (INT-030). */
function admits(choice: Associable, other: Associable): boolean {
  return choice.matchGroup?.includes(other.identifier) ?? true;
}

/**
 * The associations an interaction's response holds, under the rules of the
 * interaction, which the associate, the match, the gap match, and their
 * graphic forms share. The next association takes the place of the one before
 * it where the interaction takes one in all, and where `yielding`, one of its
 * two choices, takes part in one at most. Each question is answered from what
 * is counted once, so that asking it of every choice stays linear in their
 * number.
 */
export class Associations {
  /** The pairs, in the order they were made. */
  readonly pairs: readonly Pair[];
  readonly #rules: AssociationRules;
  /** The choices of the interaction, whose names the messages tell. */
  readonly #choices: readonly Associable[];
  /** The identifiers that each identifier is associated with, in order. */
  readonly #partners: ReadonlyMap<string, ReadonlySet<string>>;

  private constructor(
    pairs: readonly Pair[],
    rules: AssociationRules,
    choices: readonly Associable[],
  ) {
    this.pairs = pairs;
    this.#rules = rules;
    this.#choices = choices;
    const partners = new Map<string, Set<string>>();
    const add = (one: string, other: string) => {
      partners.set(one, (partners.get(one) ?? new Set()).add(other));
    };
    for (const [first, second] of pairs) {
      add(first, second);
      add(second, first);
    }
    this.#partners = partners;
  }

  /**
   * The associations the response of `host` holds, each a value of the base
   * type `type`, among `choices`. The interaction allows one association when
   * the response holds a single pair, and otherwise its `max-associations`, 0
   * for no limit, whose default the QTI 3.0.1 XSD gives as 1.
   */
  static of(
    { declaration, interaction, response }: InteractionElement,
    type: "pair" | "directedPair",
    choices: readonly Associable[],
  ): Associations {
    const cardinality =
      declaration?.cardinality === "single" ? "single" : "multiple";
    const most =
      cardinality === "single"
        ? 1
        : Number(interaction.getAttribute("max-associations") ?? "1");
    const pairs = valuesOf(response, type).map((pair) => {
      const [first, second] = pair as [unknown, unknown];
      return [String(first), String(second)] as const;
    });
    return new Associations(pairs, { type, cardinality, most }, choices);
  }

  /** The most associations the interaction takes, 0 for no limit. */
  get most(): number {
    return this.#rules.most;
  }

  /** Whether `first` and `second` are associated. */
  has(first: Associable, second: Associable): boolean {
    return (
      this.#partners.get(first.identifier)?.has(second.identifier) ?? false
    );
  }

  /**
   * What the candidate is told where `first`, or `first` with `second`,
   * cannot be in the next association: that a match group forbids it, that
   * one of the two is matched already, and with what, or that the interaction
   * takes no more.
   */
  refusalOf(
    first: Associable,
    second?: Associable,
    yielding?: Associable,
  ): Refusal | undefined {
    if (second !== undefined) {
      if (!admits(first, second) || !admits(second, first)) {
        return ({ strings }) => strings.association.unpairable;
      }
      if (this.has(first, second)) {
        return this.#matchedAlready(first);
      }
    }
    const yields = yielding?.matchMax === 1 && this.isUsedUp(yielding);
    const usedUp = [first, second].find(
      (choice) =>
        choice !== undefined &&
        this.isUsedUp(choice) &&
        !(yields && choice === yielding),
    );
    if (usedUp !== undefined) {
      return this.#matchedAlready(usedUp);
    }
    const isFull = this.most > 1 && this.pairs.length >= this.most;
    return isFull && !yields ? "max_associations" : undefined;
  }

  /**
   * Whether `choice` takes part in as many associations as it may, and none of
   * them makes way for the next.
   */
  isUsedUp({ identifier, matchMax }: Associable): boolean {
    return (
      this.most !== 1 &&
      matchMax > 0 &&
      (this.#partners.get(identifier)?.size ?? 0) >= matchMax
    );
  }

  /** The associations with that of `first` and `second` made last. */
  with(
    first: Associable,
    second: Associable,
    yielding?: Associable,
  ): Associations {
    const { pairs } = this.without(
      (pair) =>
        this.most === 1 ||
        (yielding?.matchMax === 1 && pair.includes(yielding.identifier)),
    );
    return this.#of([...pairs, [first.identifier, second.identifier]]);
  }

  /** The associations but those that `isUndone` tells, by pair and place. */
  without(isUndone: (pair: Pair, index: number) => boolean): Associations {
    return this.#of(this.pairs.filter((pair, index) => !isUndone(pair, index)));
  }

  /** The response that holds the associations. */
  response(): QtiValue {
    return responseOf(this.pairs, this.#rules.type, this.#rules.cardinality);
  }

  #of(pairs: readonly Pair[]): Associations {
    return new Associations(pairs, this.#rules, this.#choices);
  }

  /** Says which choices `choice` is matched with. */
  #matchedAlready({ identifier, name }: Associable): Refusal {
    return ({ language, strings }) => {
      const partners = this.#partners.get(identifier);
      return strings.association.matched(
        name(),
        new Intl.ListFormat(language).format(
          this.#choices
            .filter((choice) => partners?.has(choice.identifier))
            .map((choice) => `“${choice.name()}”`),
        ),
      );
    };
  }
}
