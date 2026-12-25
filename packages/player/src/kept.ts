import type { AttemptId, ItemKey } from "@provatia/attempt-controller";
import type { ToggledSupport } from "@provatia/player-components";

/** The names the device keeps with an attempt, of each kind. */
interface Names {
  /** The questions the candidate flagged. */
  readonly flags: ItemKey;
  /** The supports that are on, of those the candidate turns on and off. */
  readonly supports: ToggledSupport;
}

/**
 * What the device keeps with an attempt until it ends, for a page that is
 * loaded again. It reaches neither the kernel nor anyone else. Where a page may
 * keep nothing on the device, it lasts as long as the page, and no answer
 * depends on it.
 */
export class KeptWithAttempt {
  /** The attempt, until it has ended. */
  #attempt: AttemptId | undefined;

  constructor(attempt: AttemptId) {
    this.#attempt = attempt;
  }

  /** The names kept as `kind`; `undefined` where none were, or none is read. */
  read<Kind extends keyof Names>(
    kind: Kind,
  ): readonly Names[Kind][] | undefined {
    try {
      const kept: unknown = JSON.parse(
        localStorage.getItem(this.#keyOf(kind)) ?? "null",
      );
      return Array.isArray(kept)
        ? kept.filter((name): name is Names[Kind] => typeof name === "string")
        : undefined;
    } catch {
      return undefined;
    }
  }

  /** Keeps `names` as `kind`, unless the attempt has ended. */
  write<Kind extends keyof Names>(
    kind: Kind,
    names: readonly Names[Kind][],
  ): void {
    if (this.#attempt !== undefined) {
      try {
        localStorage.setItem(this.#keyOf(kind), JSON.stringify(names));
      } catch {
        // The page has them still.
      }
    }
  }

  /** Leaves nothing on the device, as the attempt has ended. */
  end(): void {
    try {
      localStorage.removeItem(this.#keyOf("flags"));
      localStorage.removeItem(this.#keyOf("supports"));
    } catch {
      // Nothing was kept.
    }
    this.#attempt = undefined;
  }

  #keyOf(kind: keyof Names): string {
    return `provatia-${kind}:${String(this.#attempt)}`;
  }
}
