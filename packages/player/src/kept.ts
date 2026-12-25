import type { AttemptId, ItemKey } from "@provatia/attempt-controller";
import type { ToggledSupport } from "@provatia/player-components";

/** Where the device keeps what it does of the attempt opened last. */
const KEY = "provatia-kept";

/** The names the device keeps with an attempt, of each kind. */
interface Names {
  /** The questions the candidate flagged. */
  readonly flags: ItemKey;
  /** The supports that are on, of those the candidate turns on and off. */
  readonly supports: ToggledSupport;
  /** The size, the colours, and whose font the candidate chose, in this order. */
  readonly display: string;
}

/** What the device keeps, as it is read there. */
type Entry = Readonly<Partial<Record<"attempt" | keyof Names, unknown>>>;

/**
 * Drops the flags, and what a candidate made of their supports, of the attempt
 * opened last on the device, as a host does once it learns that the attempt
 * continues in another browser.
 */
export function forgetFlagsAndSupports(): void {
  try {
    localStorage.removeItem(KEY);
  } catch {
    // Nothing was kept.
  }
}

/**
 * What the device keeps with an attempt until it ends or another is opened
 * there, for a page that is loaded again. It reaches neither the kernel nor
 * anyone else. Where a page may keep nothing on the device, it lasts as long as
 * the page, and no answer depends on it.
 */
export class KeptWithAttempt {
  readonly #attempt: AttemptId;
  #hasEnded = false;

  constructor(attempt: AttemptId) {
    this.#attempt = attempt;
    if (this.#entry === undefined) {
      forgetFlagsAndSupports();
    }
  }

  /** The names kept as `kind`; `undefined` where none were, or none is read. */
  read<Kind extends keyof Names>(
    kind: Kind,
  ): readonly Names[Kind][] | undefined {
    const kept = this.#entry?.[kind];
    return Array.isArray(kept)
      ? kept.filter((name): name is Names[Kind] => typeof name === "string")
      : undefined;
  }

  /** Keeps `names` as `kind`, unless the attempt has ended. */
  write<Kind extends keyof Names>(
    kind: Kind,
    names: readonly Names[Kind][],
  ): void {
    if (!this.#hasEnded) {
      try {
        localStorage.setItem(
          KEY,
          JSON.stringify({
            ...this.#entry,
            attempt: this.#attempt,
            [kind]: names,
          }),
        );
      } catch {
        // The page has them still.
      }
    }
  }

  /** Leaves nothing of the attempt on the device, as it has ended. */
  end(): void {
    if (this.#entry !== undefined) {
      forgetFlagsAndSupports();
    }
    this.#hasEnded = true;
  }

  /** What the device keeps, where it is of this attempt. */
  get #entry(): Entry | undefined {
    try {
      const kept = JSON.parse(
        localStorage.getItem(KEY) ?? "null",
      ) as Entry | null;
      return kept?.attempt === this.#attempt ? kept : undefined;
    } catch {
      return undefined;
    }
  }
}
