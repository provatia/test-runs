/**
 * What the verdicts of the testing programmes say of the runs in a browser,
 * and which of them a run does not bear out. `provatia-programmes run` judges
 * the scripts alike.
 */
import { globSync, readFileSync } from "node:fs";
import { dirname } from "node:path";

/** What begins the name of a run in a browser in a verdict. */
const BROWSER = "browser: ";

/** A verdict that names a run. */
interface Verdict {
  /** Its programme and its demand, such as `toefl-itp: /recording-plays-once`. */
  readonly place: string;
  readonly isMet: boolean;
}

/** The verdicts that the directory `programmes` holds. */
export class Verdicts {
  /** Those that name each run, by the run's programme and its name. */
  readonly #named = new Map<string, Map<string, Verdict[]>>();

  constructor(programmes: URL) {
    for (const file of globSync("*/verdicts.json", { cwd: programmes })) {
      const demands = JSON.parse(
        readFileSync(new URL(file, programmes), "utf8"),
      ) as Record<string, string[] | { runs: string[] }>;
      for (const [demand, verdict] of Object.entries(demands)) {
        // The runs alone show their demand met.
        const isMet = Array.isArray(verdict);
        const runs = isMet ? verdict : verdict.runs;
        for (const run of runs.filter((each) => each.includes(BROWSER))) {
          // A run of another programme stands behind its directory.
          const [shared = "", name = ""] = run.split(BROWSER);
          const programme = shared.replace("/", "") || dirname(file);
          const named =
            this.#named.get(programme) ?? new Map<string, Verdict[]>();
          this.#named.set(programme, named);
          named.set(name, [
            ...(named.get(name) ?? []),
            { place: `${dirname(file)}: /${demand}`, isMet },
          ]);
        }
      }
    }
  }

  /** The programmes with a run in a browser. */
  programmes(): string[] {
    return [...this.#named.keys()];
  }

  /**
   * What is wrong with the run `name` of `programme`, which failed as `failed`
   * says or passed: each verdict it does not bear out, and that no verdict
   * names it, since it then shows nothing.
   */
  problems(programme: string, name: string, failed?: string): string[] {
    const verdicts = this.#named.get(programme)?.get(name);
    if (verdicts === undefined) {
      return [`no verdict names the run "${name}"`];
    }
    return verdicts.flatMap(({ place, isMet }) => {
      if (isMet && failed !== undefined) {
        return `${place}: recorded met, and its run "${name}" failed: ${failed}`;
      }
      return !isMet && failed === undefined
        ? `${place}: recorded unmet, and its run "${name}" passes: the demand is met`
        : [];
    });
  }

  /** The runs of `programme` that a verdict names and `performed` lacks. */
  missing(programme: string, performed: readonly string[]): string[] {
    const named = this.#named.get(programme)?.keys() ?? [];
    return [...named].filter((name) => !performed.includes(name));
  }
}

/** Those of the repository. */
export const VERDICTS = new Verdicts(
  new URL("../../../../programmes/", import.meta.url),
);
