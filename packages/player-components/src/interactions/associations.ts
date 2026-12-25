import type { QtiValue } from "@provatia/kernel-client";

import { responseOf, valuesOf } from "../content/response-values.js";

/**
 * A choice that takes part in associations, as its QTI element declares
 * it: its identifier, the most associations it takes part in, 0 for no
 * limit, and the identifiers it may be associated with, when it names any.
 */
export interface Associable {
  readonly identifier: string;
  readonly matchMax: number;
  readonly matchGroup: readonly string[] | undefined;
}

/** A pair of choice identifiers, from a source to a target where directed. */
type Pair = readonly [string, string];

/** What an interaction allows of its associations. */
interface AssociationRules {
  /** The most associations, 0 for no limit. */
  readonly maxAssociations: number;
  /**
   * Whether the order of a pair counts: a directed pair, from a source to
   * a target, against an undirected one.
   */
  readonly isDirected: boolean;
  /** The cardinality of the response the pairs are recorded in. */
  readonly cardinality: "single" | "multiple";
}

/** The base type of a pair the rules `rules` make. */
function baseTypeOf(rules: AssociationRules): "pair" | "directedPair" {
  return rules.isDirected ? "directedPair" : "pair";
}

/** `element`, a choice, as an associable choice. */
export function associable(element: Element): Associable {
  const group = element.getAttribute("match-group");
  return {
    identifier: element.getAttribute("identifier") ?? "",
    matchMax: Number(element.getAttribute("match-max") ?? "0"),
    matchGroup: group === null ? undefined : group.trim().split(/\s+/),
  };
}

/**
 * The associations an interaction's response holds, under the rules of
 * the interaction, which the associate, the match, the gap match, and
 * their graphic forms share. Each question about a pair or a choice is
 * answered from sets built once, so a component that asks it for each of
 * its choices does work linear in their number.
 */
export class Associations {
  /** The pairs, in the order they were made. */
  readonly pairs: readonly Pair[];
  readonly #rules: AssociationRules;
  /** The key of each pair, as {@link Associations.#keyOf} writes it. */
  readonly #keys: ReadonlySet<string>;
  /** How many pairs each identifier takes part in. */
  readonly #counts: ReadonlyMap<string, number>;

  private constructor(pairs: readonly Pair[], rules: AssociationRules) {
    this.pairs = pairs;
    this.#rules = rules;
    this.#keys = new Set(
      pairs.map(([first, second]) => this.#keyOf(first, second)),
    );
    const counts = new Map<string, number>();
    for (const identifier of pairs.flat()) {
      counts.set(identifier, (counts.get(identifier) ?? 0) + 1);
    }
    this.#counts = counts;
  }

  /**
   * The associations `response` holds for `interaction`, bound to a
   * response of `cardinality`, whose pairs are directed where `isDirected`.
   * The interaction allows one association when the response holds a
   * single pair, and otherwise its `max-associations`, 0 for no limit,
   * whose default the QTI 3.0.1 XSD gives as 1.
   */
  static of(
    response: QtiValue | undefined,
    interaction: Element,
    cardinality: string | undefined,
    isDirected: boolean,
  ): Associations {
    const rules: AssociationRules = {
      maxAssociations:
        cardinality === "single"
          ? 1
          : Number(interaction.getAttribute("max-associations") ?? "1"),
      isDirected,
      cardinality: cardinality === "single" ? "single" : "multiple",
    };
    const pairs = valuesOf(response, baseTypeOf(rules)).map((pair) => {
      const [first, second] = pair as [unknown, unknown];
      return [String(first), String(second)] as const;
    });
    return new Associations(pairs, rules);
  }

  /** Whether as many pairs are made as the interaction allows. */
  get isFull(): boolean {
    const { maxAssociations } = this.#rules;
    return maxAssociations > 0 && this.pairs.length >= maxAssociations;
  }

  /** Whether the pair of `first` and `second` is made. */
  has(first: string, second: string): boolean {
    return this.#keys.has(this.#keyOf(first, second));
  }

  /** The pairs that `identifier`, a choice or a target, takes part in. */
  of(identifier: string): Pair[] {
    return this.pairs.filter((pair) => pair.includes(identifier));
  }

  /**
   * Whether `choice` may take part in a further pair: the interaction and
   * the choice take part in fewer associations than they may.
   */
  mayTakePart(choice: Associable): boolean {
    return (
      !this.isFull &&
      (choice.matchMax === 0 ||
        (this.#counts.get(choice.identifier) ?? 0) < choice.matchMax)
    );
  }

  /**
   * Whether `first` and `second` may be associated: they differ, each may
   * take part in a further pair, the pair is not made already, and each
   * choice that names a match group names the other (INT-030).
   */
  mayAssociate(first: Associable, second: Associable): boolean {
    return (
      first.identifier !== second.identifier &&
      this.mayTakePart(first) &&
      this.mayTakePart(second) &&
      !this.has(first.identifier, second.identifier) &&
      (first.matchGroup?.includes(second.identifier) ?? true) &&
      (second.matchGroup?.includes(first.identifier) ?? true)
    );
  }

  /**
   * The associations once the pair of `first` and `second` is made, where
   * the rules allow it, or `undefined`. Where `isFilling`, `second` is a
   * target that `first` fills, and a target that takes one choice at most
   * has the choice it holds replaced.
   */
  with(
    first: Associable,
    second: Associable,
    isFilling = false,
  ): Associations | undefined {
    const others =
      isFilling && second.matchMax === 1
        ? this.without(second.identifier)
        : this;
    return others.mayAssociate(first, second)
      ? new Associations(
          [...others.pairs, [first.identifier, second.identifier]],
          this.#rules,
        )
      : undefined;
  }

  /** The associations without the pairs `identifier` takes part in. */
  without(identifier: string): Associations {
    return new Associations(
      this.pairs.filter((pair) => !pair.includes(identifier)),
      this.#rules,
    );
  }

  /** The associations without the pair at `index`. */
  withoutPair(index: number): Associations {
    return new Associations(
      this.pairs.filter((_, other) => other !== index),
      this.#rules,
    );
  }

  /** The associations without the pair of `first` and `second`. */
  withoutPairOf(first: string, second: string): Associations {
    const key = this.#keyOf(first, second);
    return new Associations(
      this.pairs.filter(([one, other]) => this.#keyOf(one, other) !== key),
      this.#rules,
    );
  }

  /** The response that holds the pairs. */
  response(): QtiValue {
    return responseOf(
      this.pairs,
      baseTypeOf(this.#rules),
      this.#rules.cardinality,
    );
  }

  /**
   * A key naming the pair of `first` and `second`, the same whatever the
   * order of an undirected pair. A QTI identifier holds no space.
   */
  #keyOf(first: string, second: string): string {
    return this.#rules.isDirected || first < second
      ? `${first} ${second}`
      : `${second} ${first}`;
  }
}
