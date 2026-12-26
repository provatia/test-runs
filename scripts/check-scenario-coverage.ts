/**
 * Fails when no test or fixture names a scenario of `openspec/specs/`, when a
 * reference names neither a scenario nor a requirement, when a document or a
 * comment quotes a title that its spec lacks or cites a decision that no
 * design has, and when two scenarios of a spec share a title. A test names one
 * as `<spec>#<title>`, with the spec's directory under `specs/`, at the end of
 * a line or a comment, or before a quote, a backslash, a backtick, a colon, or
 * a period that ends a line, so that a title does not name a shorter one it
 * begins with. What an active change adds is asked for once the change is
 * archived, and what it modifies or removes no longer.
 */
import {
  type Finding,
  placeOf,
  report,
  type RepositoryFile,
  repositoryFiles,
} from "./lib/workspace.ts";

/** A spec of the main specs or of an active change; its name is the group. */
const SPEC_FILE =
  /^openspec\/(?:specs|changes\/(?!archive\/)[^/]+\/specs)\/(.+)\/spec\.md$/;

/** What ends a title a reference names. */
const TITLE_END = String.raw`(?=$|[\\\`":]| \*/|\.$)`;

/** A requirement or a scenario of a spec. */
interface Titled {
  readonly kind: "Requirement" | "Scenario";
  readonly title: string;
}

/** The requirements and scenarios of `text`, in order. */
function titled(text: string): Titled[] {
  return Array.from(
    text.matchAll(/^##+ (Requirement|Scenario): (.+?)\s*$/gm),
    ([, kind, title = ""]) => ({ kind: kind as Titled["kind"], title }),
  );
}

/** The scenarios of each requirement of `titles`, by its title. */
function scenariosByRequirement(
  titles: readonly Titled[],
): Map<string, string[]> {
  const scenarios = new Map<string, string[]>();
  let ofRequirement: string[] = [];
  for (const { kind, title } of titles) {
    if (kind === "Requirement") {
      ofRequirement = [];
      scenarios.set(title, ofRequirement);
    } else {
      ofRequirement.push(title);
    }
  }
  return scenarios;
}

/**
 * The scenarios a test must name, each as `<spec>#<title>`: those of the main
 * specs, but for a requirement that an active change modifies or removes.
 */
export function scenariosOf(specs: readonly RepositoryFile[]): Set<string> {
  const read = specs.map(({ path, text }) => ({
    isMain: path.startsWith("openspec/specs/"),
    requirements: Array.from(
      scenariosByRequirement(titled(text)),
      ([requirement, scenarios]) => {
        const named = (title: string) =>
          `${SPEC_FILE.exec(path)?.[1] ?? ""}#${title}`;
        return {
          requirement: named(requirement),
          scenarios: scenarios.map(named),
        };
      },
    ),
  }));
  const requirementsOf = (main: boolean) =>
    read
      .filter(({ isMain }) => isMain === main)
      .flatMap(({ requirements }) => requirements);
  const changed = new Set(
    requirementsOf(false).map(({ requirement }) => requirement),
  );
  return new Set(
    requirementsOf(true)
      .filter(({ requirement }) => !changed.has(requirement))
      .flatMap(({ scenarios }) => scenarios),
  );
}

/** The scenarios that nothing in `text` names. */
export function unnamed(
  scenarios: ReadonlySet<string>,
  text: string,
): string[] {
  // The few lines that name a spec, since each scenario is looked for anew.
  const references = (text.match(/[a-z/-]+#.*$/gm) ?? []).join("\n");
  return [...scenarios].filter(
    (scenario) =>
      !new RegExp(`${RegExp.escape(scenario)}${TITLE_END}`, "m").test(
        references,
      ),
  );
}

/**
 * The directories of `specs`, as an alternation: a spec that is gone is named
 * like the others of its directory.
 */
function directoriesOf(specs: readonly RepositoryFile[]): string {
  const directories = new Set(
    specs.map(({ path }) => SPEC_FILE.exec(path)?.[1]?.split("/")[0] ?? ""),
  );
  return [...directories].map((name) => RegExp.escape(name)).join("|");
}

/**
 * The references in `files` to a spec of `specs` whose title is in none of
 * `titles`.
 */
export function unknownReferences(
  specs: readonly RepositoryFile[],
  titles: ReadonlySet<string>,
  files: readonly RepositoryFile[],
): Finding[] {
  const reference = new RegExp(
    `(?<![\\w/-])(?:${directoriesOf(specs)})(?:/[a-z-]+)+#[^\\n\\\\\`":]+?${TITLE_END}`,
    "gm",
  );
  return files.flatMap((file) =>
    Array.from(file.text.matchAll(reference))
      .filter(([named]) => !titles.has(named))
      .map(({ 0: named, index }): Finding => ({
        place: placeOf(file, index),
        message: `${named} names no scenario or requirement`,
      })),
  );
}

/** The references to a spec that one comment of `files` holds twice. */
export function repeatedReferences(
  files: readonly RepositoryFile[],
): Finding[] {
  const line = String.raw`\s*(?:///?|\*) `;
  const repeated = new RegExp(
    `^${line}(\\S+/\\S+#.+)\n(?:${line}.*\n)*?${line}\\1$`,
    "gm",
  );
  return files.flatMap((file) =>
    Array.from(
      file.text.matchAll(repeated),
      ({ 1: named = "", index }): Finding => ({
        place: placeOf(file, index),
        message: `one comment names ${named} twice`,
      }),
    ),
  );
}

/** What stands between two words of a comment or a document: a line's end too. */
const GAP = String.raw`(?:\s*\n\s*(?:(?://[/!]?|--|[*#]) *)?|\s+)`;

/**
 * The titles that `files` quote after the path of a spec of `specs`, as in
 * `specs/<spec>` "<title>", "<title>", and "<title>", and that are in none of
 * `titles`. A path in backticks may leave out `specs/`.
 */
export function unknownQuotations(
  specs: readonly RepositoryFile[],
  titles: ReadonlySet<string>,
  files: readonly RepositoryFile[],
): Finding[] {
  const quotation = new RegExp(
    `(?:\\bspecs/|\`(?=(?:${directoriesOf(specs)})/))([a-z-]+(?:/[a-z-]+)+)\`?,?${GAP}("[^"]+"(?:,?${GAP}(?:(?:and|or)${GAP})?"[^"]+")*)`,
    "g",
  );
  const gaps = new RegExp(GAP, "g");
  return files.flatMap((file) =>
    Array.from(file.text.matchAll(quotation)).flatMap(
      ({ 1: spec = "", 2: quoted = "", index }) =>
        Array.from(
          quoted.matchAll(/"([^"]+)"/g),
          ([, title = ""]) => `${spec}#${title.replaceAll(gaps, " ")}`,
        )
          .filter((named) => !titles.has(named))
          .map((named): Finding => ({
            place: placeOf(file, index),
            message: `${named} names no scenario or requirement`,
          })),
    ),
  );
}

/**
 * The design decisions that `files` cite, one or a list, by a title that is
 * in none of `titles`. A title may be a link, and JSON escapes its quotes.
 */
export function unknownDecisions(
  titles: ReadonlySet<string>,
  files: readonly RepositoryFile[],
): Finding[] {
  const quoted = String.raw`\\?"[^"]+"`;
  const citation = new RegExp(
    String.raw`\b[Dd]ecisions?(?:\]\([^)]*\))?${GAP}(${quoted}(?:,?${GAP}(?:(?:and|or)${GAP})?${quoted})*)`,
    "g",
  );
  const gaps = new RegExp(GAP, "g");
  return files.flatMap((file) =>
    Array.from(file.text.matchAll(citation)).flatMap(
      ({ 1: cited = "", index }) =>
        Array.from(cited.matchAll(/"\[?([^"\]\\]+)[^"]*"/g), ([, title = ""]) =>
          title.replaceAll(gaps, " "),
        )
          .filter((title) => !titles.has(title))
          .map((title): Finding => ({
            place: placeOf(file, index),
            message: `"${title}" is the title of no decision`,
          })),
    ),
  );
}

/** The scenarios of `specs` whose title an earlier one of its spec has. */
export function repeatedScenarios(specs: readonly RepositoryFile[]): Finding[] {
  return specs.flatMap((file) => {
    const seen = new Set<string>();
    return Array.from(
      file.text.matchAll(/^###+ Scenario: (.+?)\s*$/gm),
    ).flatMap(({ 1: title = "", index }): Finding[] => {
      const repeated = seen.has(title);
      seen.add(title);
      return repeated
        ? [
            {
              place: placeOf(file, index),
              message: `another scenario of the spec is titled ${title}`,
            },
          ]
        : [];
    });
  });
}

/** What is wrong in `repository`, the files of it that git knows. */
export function findingsIn(repository: readonly RepositoryFile[]): Finding[] {
  const at = (pattern: RegExp) =>
    repository.filter(({ path }) => pattern.test(path));
  const specs = at(SPEC_FILE);
  const titles = new Set(
    specs.flatMap(({ path, text }) =>
      titled(text).map(
        ({ title }) => `${SPEC_FILE.exec(path)?.[1] ?? ""}#${title}`,
      ),
    ),
  );
  const decisions = new Set(
    at(/^openspec\/changes\/.+\/design\.md$/).flatMap(({ text }) =>
      Array.from(text.matchAll(/^#### (.+)$/gm), ([, title = ""]) => title),
    ),
  );
  const files = at(/^(?!openspec\/).*(?<!\.md)$/);
  const citing = [...files, ...at(/\.md$/)];
  return [
    ...unnamed(
      scenariosOf(specs),
      files.map(({ text }) => text).join("\n"),
    ).map((place) => ({
      place,
      message: "no test or fixture names the scenario",
    })),
    ...unknownReferences(specs, titles, files),
    ...repeatedReferences(files),
    ...unknownQuotations(specs, titles, citing),
    ...unknownDecisions(decisions, citing),
    ...repeatedScenarios(specs),
  ];
}

if (import.meta.main) {
  report(findingsIn(repositoryFiles(/./)));
}
