/**
 * Fails when no test or fixture names a scenario of `openspec/specs/` or of
 * an active change, when no task of a change verifies a requirement whole,
 * when a reference names neither a scenario nor a requirement, when a
 * document or a comment quotes a title that its spec lacks or cites a
 * decision that no design has, when two scenarios of a spec share a title,
 * and when two tasks of a change share a number. A scenario that only unticked tasks of its change quote
 * is not asked for yet. A test names one as `<spec>#<title>`, with the spec's
 * directory under `specs/`, at the end of a line or a comment, or before a
 * quote, a backslash, a backtick, a colon, or a period that ends a line, so
 * that a title does not name a shorter one it begins with. A requirement of
 * `openspec/specs/` that an active change modifies or removes has the
 * scenarios of the change's delta in the place of its own.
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

/** The tasks of an active change; its name is the group. */
const TASKS_FILE = /^openspec\/changes\/(?!archive\/)([^/]+)\/tasks\.md$/;

/** The tasks of a change, an archived one too. */
const TASKS_OF_ANY_CHANGE = /^openspec\/changes\/.+\/tasks\.md$/;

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
 * The scenarios that the task `text` quotes, each as `<spec>#<title>`. A
 * task names a spec in backticks and quotes its titles after it: a
 * requirement for all its scenarios, or a scenario, alone or directly after
 * its requirement.
 */
function quotedBy(
  text: string,
  specs: ReadonlyMap<string, ReadonlyMap<string, readonly string[]>>,
): string[] {
  let spec = "";
  return Array.from(
    text.matchAll(/`([^`]+)`|"([^"]+)"(?: "([^"]+)")?/g),
  ).flatMap(([, code, first = "", second]) => {
    if (code !== undefined) {
      spec = specs.has(code) ? code : spec;
      return [];
    }
    const requirements = specs.get(spec);
    const titles =
      second === undefined ? (requirements?.get(first) ?? [first]) : [second];
    return titles.map((title) => `${spec}#${title}`);
  });
}

/**
 * The scenarios of the change whose tasks `tasks` holds that wait for a task:
 * those that tasks quote, and no ticked one does.
 */
function waitingScenarios(
  { path, text }: RepositoryFile,
  specs: readonly RepositoryFile[],
): Set<string> {
  const change = `openspec/changes/${TASKS_FILE.exec(path)?.[1] ?? ""}/`;
  const ofChange = new Map(
    specs
      .filter((spec) => spec.path.startsWith(change))
      .map((spec) => [
        SPEC_FILE.exec(spec.path)?.[1] ?? "",
        scenariosByRequirement(titled(spec.text)),
      ]),
  );
  const quoted = (state: string) =>
    Array.from(
      text.matchAll(new RegExp(`^- \\[${state}\\] (.+)$`, "gm")),
      ([, task = ""]) => quotedBy(task, ofChange),
    ).flat();
  return new Set(quoted(" ")).difference(new Set(quoted("x")));
}

/**
 * The scenarios a test must name, each as `<spec>#<title>`: those of the
 * main specs, but for a requirement an active change modifies or removes,
 * and those an active change adds or modifies, but for what waits for one of
 * its `tasks`.
 */
export function scenariosOf(
  specs: readonly RepositoryFile[],
  tasks: readonly RepositoryFile[],
): Set<string> {
  const waiting = new Map(
    tasks.map((file) => [
      TASKS_FILE.exec(file.path)?.[1],
      waitingScenarios(file, specs),
    ]),
  );
  const read = specs.map(({ path, text }) => ({
    spec: SPEC_FILE.exec(path)?.[1] ?? "",
    isMain: path.startsWith("openspec/specs/"),
    waiting: waiting.get(/^openspec\/changes\/([^/]+)\//.exec(path)?.[1]),
    titles: titled(text),
  }));
  const superseded = new Set(
    read.flatMap(({ spec, isMain, titles }) =>
      isMain
        ? []
        : titles
            .filter(({ kind }) => kind === "Requirement")
            .map(({ title }) => `${spec}#${title}`),
    ),
  );
  const scenarios = new Set<string>();
  for (const { spec, isMain, waiting, titles } of read) {
    let requirement = "";
    for (const { kind, title } of titles) {
      if (kind === "Requirement") {
        requirement = `${spec}#${title}`;
      } else if (
        isMain
          ? !superseded.has(requirement)
          : !waiting?.has(`${spec}#${title}`)
      ) {
        scenarios.add(`${spec}#${title}`);
      }
    }
  }
  return scenarios;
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

/** A title that a file quotes after the path of its spec. */
interface Quotation {
  readonly file: RepositoryFile;
  /** Where in the text of `file` the path stands. */
  readonly index: number;
  /** `<spec>#<title>`. */
  readonly named: string;
}

/**
 * The titles that `files` quote after the path of a spec of `specs`, as in
 * `specs/<spec>` "<title>", "<title>", and "<title>". A path in backticks may
 * leave out `specs/`.
 */
function quotations(
  specs: readonly RepositoryFile[],
  files: readonly RepositoryFile[],
): Quotation[] {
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
          ([, title = ""]): Quotation => ({
            file,
            index,
            named: `${spec}#${title.replaceAll(gaps, " ")}`,
          }),
        ),
    ),
  );
}

/** The {@link quotations} of `files` whose title is in none of `titles`. */
export function unknownQuotations(
  specs: readonly RepositoryFile[],
  titles: ReadonlySet<string>,
  files: readonly RepositoryFile[],
): Finding[] {
  return quotations(specs, files)
    .filter(({ named }) => !titles.has(named))
    .map(({ file, index, named }) => ({
      place: placeOf(file, index),
      message: `${named} names no scenario or requirement`,
    }));
}

/**
 * The requirements of the main `specs` that no task of `tasks` verifies
 * whole. What a task quotes after "part of" it builds in part, and a
 * requirement directly before one of its scenarios stands for that one alone.
 */
export function withoutTask(
  specs: readonly RepositoryFile[],
  tasks: readonly RepositoryFile[],
): Finding[] {
  const whole = tasks.map(({ path, text }) => ({
    path,
    text: text.replaceAll(/; part of `.*$|"[^"]+" (?=")/gm, ""),
  }));
  const verified = new Set(quotations(specs, whole).map(({ named }) => named));
  return specs
    .filter(({ path }) => path.startsWith("openspec/specs/"))
    .flatMap((file) => {
      const spec = SPEC_FILE.exec(file.path)?.[1] ?? "";
      return Array.from(file.text.matchAll(/^### Requirement: (.+?)\s*$/gm))
        .filter(([, title = ""]) => !verified.has(`${spec}#${title}`))
        .map(({ 1: title = "", index }) => ({
          place: placeOf(file, index),
          message: `no task verifies ${title}: quote it in the task that builds it, as \`${spec}\` "${title}"`,
        }));
    });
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

/** The tasks of `files` whose number an earlier one of its change has. */
export function repeatedTasks(files: readonly RepositoryFile[]): Finding[] {
  return files.flatMap((file) => {
    const seen = new Set<string>();
    return Array.from(file.text.matchAll(/^- \[[ x]\] ([\d.]+)/gm))
      .filter(({ 1: number = "" }) => {
        const repeated = seen.has(number);
        seen.add(number);
        return repeated;
      })
      .map(({ 1: number = "", index }) => ({
        place: placeOf(file, index),
        message: `another task has the number ${number}`,
      }));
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
  const tasks = at(TASKS_OF_ANY_CHANGE);
  return [
    ...unnamed(
      scenariosOf(specs, at(TASKS_FILE)),
      files.map(({ text }) => text).join("\n"),
    ).map((place) => ({
      place,
      message: "no test or fixture names the scenario",
    })),
    ...unknownReferences(specs, titles, files),
    ...repeatedReferences(files),
    ...withoutTask(specs, tasks),
    ...unknownQuotations(specs, titles, citing),
    ...unknownDecisions(decisions, citing),
    ...repeatedScenarios(specs),
    ...repeatedTasks(tasks),
  ];
}

if (import.meta.main) {
  report(findingsIn(repositoryFiles(/./)));
}
