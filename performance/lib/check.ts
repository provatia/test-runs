/** What a check of the budgets is, and what it finds. */
import type { Environment } from "./environment.ts";

/** A row of `baseline.md`. */
export interface Measurement {
  /** What was measured: a scenario, and the part of it where it has several. */
  readonly of: string;
  readonly measured: string;
  /** Whether the scenario holds. */
  readonly met: boolean;
}

/** A check, which measures on an environment started for it alone. */
export interface Check {
  readonly environment: Environment;
  /**
   * Measures at the scenarios' sizes, or, when `short`, at sizes that show
   * in seconds that the check works, and whose results mean nothing.
   */
  measure(short: boolean): Promise<readonly Measurement[]>;
}
