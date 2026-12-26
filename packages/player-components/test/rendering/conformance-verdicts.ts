/**
 * A Vitest reporter of the run of the rendering fixtures: it writes the
 * player's verdict on each fixture that ran to the file Vitest's option
 * `outputFile.conformance` names, relative to the package, a line for each
 * in the form the conformance runner gives a fixture's verdict, from which
 * `provatia-conformance report` writes the player's conformance report, as
 * `conformance/README.md` describes. Each test of the run opens its name
 * with its fixture's identifier, which holds no space or `:`, and a fixture
 * passes when every test of it that ran, in each modality, passes.
 */
import { mkdir, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";

import type { Reporter, TestCase, TestModule, Vitest } from "vitest/node";

/** The key of the option `outputFile` that names the file of the verdicts. */
const OUTPUT_KEY = "conformance";

/** The fixture `test` checks, by the identifier its name opens with. */
function fixtureOf(test: TestCase): string {
  const [fixture = test.name] = test.name.split(/[ :]/);
  return fixture;
}

/** The verdicts, written once the run ends. */
export default class ConformanceVerdicts implements Reporter {
  #file = "";

  onInit(vitest: Vitest): void {
    const { outputFile, root } = vitest.config;
    const file =
      typeof outputFile === "object" ? outputFile[OUTPUT_KEY] : undefined;
    if (file === undefined) {
      throw new Error(
        `name the file of the verdicts with --outputFile.${OUTPUT_KEY}`,
      );
    }
    this.#file = resolve(root, file);
  }

  async onTestRunEnd(testModules: readonly TestModule[]): Promise<void> {
    // The first line of the first error of the first failed test of each
    // fixture, or undefined while none of its tests has failed.
    const failures = new Map<string, string | undefined>();
    for (const module of testModules) {
      for (const test of module.children.allTests()) {
        const result = test.result();
        const fixture = fixtureOf(test);
        if (result.state === "failed" && failures.get(fixture) === undefined) {
          const [line = ""] = (result.errors[0]?.message ?? "").split("\n");
          failures.set(fixture, line);
        } else if (result.state === "passed" && !failures.has(fixture)) {
          failures.set(fixture, undefined);
        }
      }
    }
    const lines = [...failures].map(([fixture, failure]) =>
      failure === undefined
        ? `${fixture}: passed\n`
        : `${fixture}: failed: ${failure}\n`,
    );
    await mkdir(dirname(this.#file), { recursive: true });
    await writeFile(this.#file, lines.join(""));
  }
}
