/**
 * Fails when a Markdown document is false or repeats another, as far as its
 * text alone shows:
 *
 * - a link, or a code span that is a path from the repository's root, leads
 *   to a file, a directory, or a heading that does not exist;
 * - a command has pnpm run a script that no package has;
 * - prose uses a term of several words that the column "Not" of
 *   `docs/glossary.md` rules out;
 * - a sentence of 15 words or more stands in two places outside `openspec/`,
 *   where scenarios may begin alike;
 * - a guide for people names in bold a control that no screen has, or a part
 *   of its name;
 * - an environment variable is named that no code reads, or the guide of
 *   installing leaves out one that a service reads;
 * - a log record is quoted that no service writes;
 * - a title in quotes behind the path of a document is none of its headings;
 * - a decision of a design names no alternative, or the proposals list other
 *   capabilities than there are specs, as `openspec/config.yaml` asks;
 * - a guide in Indonesian lacks a section, a row, a step, or a paragraph of the
 *   English one, or has one more;
 * - no page of `docs/platform-api/` names an operation of its description;
 * - a message of a sequence diagram holds a semicolon.
 */
import { posix } from "node:path";

import {
  type Finding,
  placeOf,
  read,
  report,
  type RepositoryFile,
  repositoryFiles,
  repositoryPaths,
  without,
} from "./lib/workspace.ts";

/** Minimum length, in words, of a sentence that stands in one place only. */
const MIN_UNIQUE_SENTENCE_WORDS = 15;

/** A path the builds and the tests write, which may be absent. */
const GENERATED = /\/(?:dist|test-results)\b|\/built-/;

/** `text` without its fenced blocks. */
function withoutBlocks(text: string): string {
  return without(/^( *)```[\s\S]*?^\1```$/gm, text);
}

/**
 * The links of `document`, and its code spans that start in a directory of
 * the repository's root or of its own, that lead to none of `known`.
 */
export function brokenReferences(
  document: RepositoryFile,
  known: ReadonlySet<string>,
): Finding[] {
  const text = withoutBlocks(document.text);
  const directory = posix.dirname(document.path);
  const leads = (path: string): boolean => {
    const name = posix.normalize(path).replace(/\/$/, "");
    return name === "." || known.has(name);
  };
  const beside = (path: string): string => posix.join(directory, path);
  const links = without(/`[^`\n]*`/g, text)
    .matchAll(/\]\((?![a-z][a-z+.-]*:)([^)\s]+)\)/g)
    .filter(
      ([, target = ""]) =>
        !leads(
          target.startsWith("#") ? document.path + target : beside(target),
        ),
    );
  const paths = text
    .matchAll(/`(\.?\w[\w.-]*)(\/[\w./-]*)(?:#[\w.-]*)?`/g)
    .filter(
      ([, first = "", rest = ""]) =>
        !GENERATED.test(rest) &&
        (known.has(first) || known.has(beside(first))) &&
        !leads(first + rest) &&
        !leads(beside(first + rest)),
    );
  return [...links, ...paths].map(({ index, 0: reference }) => ({
    place: placeOf(document, index),
    message: `${reference} leads nowhere`,
  }));
}

/** The place of `heading` in the document at `path`, as links name it. */
function anchorOf(path: string, heading: string): string {
  const name = heading.toLowerCase().replace(/[^\p{L}\p{N}_ -]/gu, "");
  return `${path}#${name.replaceAll(" ", "-")}`;
}

/** The places of the headings of `document`, as links name them. */
export function anchorsOf({ path, text }: RepositoryFile): string[] {
  return Array.from(
    withoutBlocks(text).matchAll(/^#+ (.+)$/gm),
    ([, heading = ""]) => anchorOf(path, heading),
  );
}

/**
 * The titles that `document` quotes behind the path of another, one or a
 * list, as in `docs/kernel.md` "Growth", whose headings `known` lacks.
 */
export function unknownHeadings(
  document: RepositoryFile,
  known: ReadonlySet<string>,
): Finding[] {
  return Array.from(
    withoutBlocks(document.text).matchAll(
      /`([\w./-]+\.md)`,? ("[^"\n]+"(?:,?(?: and)? "[^"\n]+")*)/g,
    ),
  ).flatMap(({ index, 1: path = "", 2: quoted = "" }) =>
    Array.from(quoted.matchAll(/"([^"]+)"/g), ([, title = ""]) => title)
      .filter((title) => !known.has(anchorOf(path, title)))
      .map((title) => ({
        place: placeOf(document, index),
        message: `${path} has no heading "${title}"`,
      })),
  );
}

/** The decisions of `design` that name no alternative. */
export function withoutAlternative(design: RepositoryFile): Finding[] {
  return Array.from(
    design.text.matchAll(/^#### (.+)$([\s\S]*?)(?=^#{1,4} |(?![\s\S]))/gm),
  )
    .filter(([, , body = ""]) => !body.includes("*Alternative"))
    .map(({ index, 1: title = "" }) => ({
      place: placeOf(design, index),
      message: `"${title}" names no alternative`,
    }));
}

/**
 * The capabilities that `proposals` list and none of `specs`, the paths of the
 * specs, defines, and the specs that no proposal lists.
 */
export function unmatchedCapabilities(
  proposals: readonly RepositoryFile[],
  specs: readonly string[],
): Finding[] {
  const defined = new Map(
    specs.map((path) => [path.replace(/^.*\/specs\/|\/spec\.md$/g, ""), path]),
  );
  const listed = proposals.flatMap((proposal) =>
    Array.from(
      proposal.text.matchAll(/^[|-] `([\w-]+(?:\/[\w-]+)+)`/gm),
      ({ index, 1: name = "" }) => ({ name, place: placeOf(proposal, index) }),
    ),
  );
  const names = new Set(listed.map(({ name }) => name));
  return [
    ...listed
      .filter(({ name }) => !defined.has(name))
      .map(({ name, place }) => ({
        place,
        message: `no spec defines the capability ${name}`,
      })),
    ...Array.from(defined)
      .filter(([name]) => !names.has(name))
      .map(([, place]) => ({
        place,
        message: "no proposal lists the spec as a capability",
      })),
  ];
}

/** The terms of several words that `glossary` rules out in every context. */
export function ruledOutTerms(glossary: string): string[] {
  return Array.from(
    glossary.matchAll(/^\|[^|\n(]*\|[^|\n(]*\|([^|\n(]*)\|$/gm),
    ([, terms = ""]) => terms.split(",").map((term) => term.trim()),
  )
    .flat()
    .filter((term) => term.includes(" "));
}

/**
 * The terms that `glossary` defines, so that a term it rules out inside one of
 * them, as "session token" inside "candidate session token", is that term.
 */
export function definedTerms(glossary: string): string[] {
  return Array.from(glossary.matchAll(/^\| ([^|\n]+?) \|/gm), ([, cell = ""]) =>
    cell.split(",").map((term) => term.replace(/\(.*\)/, "").trim()),
  ).flat();
}

/**
 * The uses in `document` of one of `terms`, outside code and outside the
 * `defined` terms that hold one.
 */
export function termFindings(
  document: RepositoryFile,
  terms: readonly string[],
  defined: readonly string[] = [],
): Finding[] {
  const prose = defined
    .filter((name) => terms.some((term) => name.includes(term)))
    .reduce(
      (text, name) =>
        without(new RegExp(`\\b${RegExp.escape(name)}\\b`, "gi"), text),
      without(/`[^`\n]*`/g, withoutBlocks(document.text)),
    );
  return terms.flatMap((term) =>
    Array.from(
      prose.matchAll(new RegExp(`\\b${RegExp.escape(term)}\\b`, "gi")),
      ({ index }) => ({
        place: placeOf(document, index),
        message: `"${term}" is a term the glossary rules out`,
      }),
    ),
  );
}

/**
 * The semicolons in the sequence diagrams of `document`. Mermaid ends a message
 * there, takes the rest for another, and draws an error in place of the whole.
 */
export function cutMessages(document: RepositoryFile): Finding[] {
  return Array.from(
    document.text.matchAll(/```mermaid\n\s*sequenceDiagram\n[\s\S]*?```/g),
  ).flatMap(({ index: start, 0: diagram }) =>
    Array.from(diagram.matchAll(/;/g), ({ index }) => ({
      place: placeOf(document, start + index),
      message: "Mermaid ends the message at its semicolon",
    })),
  );
}

/** The long sentences that stand in two places of `documents`. */
export function repeatedSentences(
  documents: readonly RepositoryFile[],
): Finding[] {
  const places = new Map<string, string>();
  return documents.flatMap((document) =>
    Array.from(
      withoutBlocks(document.text).matchAll(
        /[^\n|]+?(?:[.!?](?=\s|\|)|(?=\|)|$)/gm,
      ),
    ).flatMap(({ index, 0: matched }) => {
      // The last of a cell of a table ends without a full stop.
      const sentence = matched.trim().replace(/\.$/, "");
      // The numbers of a list, such as of criteria, are no words.
      const words = sentence.match(/(?<!\S)[^\s\d]\S*/g) ?? [];
      if (words.length < MIN_UNIQUE_SENTENCE_WORDS) {
        return [];
      }
      const place = placeOf(document, index);
      const earlier = places.get(sentence);
      places.set(sentence, earlier ?? place);
      return earlier === undefined
        ? []
        : [{ place, message: `the sentence also stands at ${earlier}` }];
    }),
  );
}

/**
 * The commands in the code of `document` that have pnpm run none of `scripts`,
 * each of which follows the `--filter` of its package, or nothing at the root.
 */
export function undeclaredScripts(
  document: RepositoryFile,
  scripts: ReadonlySet<string>,
): Finding[] {
  return Array.from(
    document.text.matchAll(/^ *```[\s\S]*?^ *```|`[^`\n]+`/gm),
  ).flatMap(({ index: start, 0: code }) =>
    Array.from(
      code.matchAll(
        /\bpnpm ((?:--filter \S+ )?(?!(?:audit|exec|install|pack)\b)[a-z][\w-]*)/g,
      ),
    )
      .filter(([, script = ""]) => !scripts.has(script))
      .map(({ index, 0: command }) => ({
        place: placeOf(document, start + index),
        message: `no package has the script that \`${command}\` runs`,
      })),
  );
}

/**
 * The operations of the API description at `path`, `description` its JSON
 * text, that `guide` leaves out.
 */
export function unnamedOperations(
  path: string,
  description: string,
  guide: string,
): Finding[] {
  const { paths } = JSON.parse(description) as {
    readonly paths: Readonly<Record<string, object>>;
  };
  return Object.entries(paths)
    .flatMap(([route, operations]) =>
      Object.keys(operations).map(
        (method) => `${method.toUpperCase()} ${route}`,
      ),
    )
    .filter(
      (operation) =>
        !new RegExp(`${RegExp.escape(operation)}(?![\\w/{-])`).test(guide),
    )
    .map((operation) => ({
      place: path,
      message: `no page of the guide names ${operation}`,
    }));
}

/** What stands around a text of the interfaces, or around what fills it in. */
const TEXT_EDGES = /["'`<>}…]|\$\{/;

/**
 * The names in bold of `guide`, a guide for people, that are no whole text of
 * `strings`, those of the interfaces, but for a mark at its end; "…" stands in
 * a name for what the screen fills in.
 */
export function unknownControls(
  guide: RepositoryFile,
  strings: string,
): Finding[] {
  const partsOf = (text: string) =>
    text.split(TEXT_EDGES).map((part) => part.trim().replace(/[.,:]$/, ""));
  // `counted(3, "question")` is shown as "3 questions".
  const written = strings
    .replace(/\s+/g, " ")
    .replace(/\bcounted\([^"]*"(\w+)"/g, '$& "$1s"');
  const shown = new Set(["", ...partsOf(written)]);
  return Array.from(guide.text.matchAll(/\*\*([^*\n]+)\*\*/g))
    .filter(([, name = ""]) => !partsOf(name).every((part) => shown.has(part)))
    .map(({ index, 0: name }) => ({
      place: placeOf(guide, index),
      message: `no screen shows ${name}`,
    }));
}

/**
 * The environment variables that `document` names and that are none of
 * `variables`, those that stand in code. The kernel reads each that begins with
 * `PROVATIA_DATABASE_URL_`, and `PROVATIA_S3_*` names several.
 */
export function unreadVariables(
  document: RepositoryFile,
  variables: ReadonlySet<string>,
): Finding[] {
  return Array.from(
    document.text.matchAll(/\bPROVATIA_(?!DATABASE_URL_)\w+\b(?!\*)/g),
  )
    .filter(([name]) => !variables.has(name))
    .map(({ index, 0: name }) => ({
      place: placeOf(document, index),
      message: `nothing reads \`${name}\``,
    }));
}

/**
 * The environment variables that `configuration`, the source of a service's,
 * declares and `guide`, that of installing, does not list; `<PREFIX>` stands
 * there for that of each service.
 */
export function unlistedVariables(
  configuration: RepositoryFile,
  guide: string,
): Finding[] {
  const listed = guide.replace(
    /`<PREFIX>(\w+)`/g,
    "`PROVATIA_$1` `PROVATIA_LTI_$1` `PROVATIA_PLATFORM_$1`",
  );
  return Array.from(
    configuration.text.matchAll(/^(?:pub )?const .+"(PROVATIA_\w+)";$/gm),
  )
    .filter(([, name = ""]) => !new RegExp(`\`${name}[\`<]`).test(listed))
    .map(({ index, 1: name = "" }) => ({
      place: placeOf(configuration, index),
      message: `docs/installing.md does not list \`${name}\``,
    }));
}

/**
 * The log records that `document` quotes, each a code span of four words or
 * more and no command, and that `sources`, the code of the services, does not
 * write: whole, or with one word that a variable gives.
 */
export function unwrittenRecords(
  document: RepositoryFile,
  sources: string,
): Finding[] {
  const isWritten = (record: string) =>
    sources.includes(record) ||
    record
      .split(" ")
      .some((_, place, words) =>
        new RegExp(words.with(place, String.raw`\{\w+\}`).join(" ")).test(
          sources,
        ),
      );
  return Array.from(
    document.text.matchAll(
      /`((?!(?:cargo|docker|pnpm) )(?:[a-z']+[,;]? ){3,}[a-z']+)`/g,
    ),
  )
    .filter(([, record = ""]) => !isWritten(record))
    .map(({ index, 1: record = "" }) => ({
      place: placeOf(document, index),
      message: `no service writes \`${record}\``,
    }));
}

/** Whether `line` of a document is a heading, a row, a step, a point, or prose. */
function kindOf(line: string): string {
  const [mark = "prose"] = /^(?:#+|\||\s*(?:\d+\.|-)) */.exec(line) ?? [];
  return mark.replace(/\d+/, "1");
}

/**
 * The first section of `translation` whose headings, rows, steps, points, and
 * paragraphs are not, one for one, those of the same section of `original`.
 */
export function translationFindings(
  original: RepositoryFile,
  translation: RepositoryFile,
): Finding[] {
  const sectionsOf = ({ text }: RepositoryFile) => text.split(/^(?=#+ )/m);
  const kindsOf = (section = "") =>
    section
      .split("\n")
      .filter((line) => line.trim() !== "")
      .map(kindOf)
      .join("\n");
  const originals = sectionsOf(original);
  const translated = sectionsOf(translation);
  const longer = originals.length > translated.length ? originals : translated;
  const at = longer.findIndex(
    (_, index) => kindsOf(originals[index]) !== kindsOf(translated[index]),
  );
  const startIn = (file: RepositoryFile, sections: readonly string[]) =>
    placeOf(file, sections.slice(0, at).join("").length);
  return at < 0
    ? []
    : [
        {
          place: startIn(translation, translated),
          message: `has other parts than ${startIn(original, originals)}`,
        },
      ];
}

if (import.meta.main) {
  const all = repositoryFiles(/\.md$/);
  // The matrix is written from the format sheets, a cell for each programme.
  const documents = repositoryFiles(
    /^(?!openspec\/|programmes\/coverage-matrix\.md$).*\.md$/,
  );
  const known = new Set([
    ...repositoryPaths().flatMap((path) =>
      path.split("/").map((_, end, parts) => parts.slice(0, end + 1).join("/")),
    ),
    ...all.flatMap(anchorsOf),
    // A spec is named by its path under `openspec/specs/`.
    ...all.map(({ path }) =>
      path.replace(/^openspec\/specs\/(.+)\/spec\.md$/, "$1"),
    ),
  ]);
  const scripts = new Set(
    repositoryFiles(/(?:^|\/)package\.json$/).flatMap(({ path, text }) => {
      const manifest = JSON.parse(text) as { name: string; scripts?: object };
      const filter =
        path === "package.json" ? "" : `--filter ${manifest.name} `;
      return Object.keys(manifest.scripts ?? {}).map((name) => filter + name);
    }),
  );
  const glossary = read("docs/glossary.md");
  const terms = ruledOutTerms(glossary);
  const defined = definedTerms(glossary);
  const guide = repositoryFiles(/^docs\/platform-api\/.*\.md$/);
  const strings = repositoryFiles(
    /^packages\/[^/]+\/src\/(?:.*\/)?locales\/.*\.ts$/,
  )
    .map(({ text }) => text)
    .join("\n");
  const services = repositoryFiles(/^crates\/[^/]+\/src\/.*\.rs$/)
    .map(({ text }) => text)
    .join("\n");
  const variables = new Set(
    repositoryFiles(/\.(?:rs|sh|ts|ya?ml)$/).flatMap(
      ({ text }) => text.match(/\bPROVATIA_\w+/g) ?? [],
    ),
  );
  report([
    ...repositoryFiles(/\.id\.md$/).flatMap((translation) => {
      const path = translation.path.replace(".id.md", ".md");
      const original = { path, text: read(path) };
      return [
        ...unknownControls(original, strings),
        ...unknownControls(translation, strings),
        ...translationFindings(original, translation),
      ];
    }),
    ...all.flatMap((document) => [
      ...brokenReferences(document, known),
      ...unknownHeadings(document, known),
      ...undeclaredScripts(document, scripts),
      ...unwrittenRecords(document, services),
      ...unreadVariables(document, variables),
      ...cutMessages(document),
      ...(document.path === "docs/glossary.md"
        ? []
        : termFindings(document, terms, defined)),
    ]),
    ...repositoryFiles(/^crates\/[^/]+\/src\/configuration\.rs$/).flatMap(
      (configuration) =>
        unlistedVariables(configuration, read("docs/installing.md")),
    ),
    ...repeatedSentences(documents),
    ...unnamedOperations(
      "docs/platform-api/openapi.json",
      read("docs/platform-api/openapi.json"),
      guide.map(({ text }) => text).join("\n"),
    ),
    ...repositoryFiles(/^openspec\/changes\/.+\/design\.md$/).flatMap(
      withoutAlternative,
    ),
    ...unmatchedCapabilities(
      repositoryFiles(/^openspec\/changes\/.+\/proposal\.md$/),
      repositoryPaths().filter((path) => /^openspec\/.+\/spec\.md$/.test(path)),
    ),
  ]);
}
