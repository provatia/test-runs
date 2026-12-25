/**
 * Fails when a Markdown document outside `openspec/` is false or repeats
 * another, as far as its text alone shows:
 *
 * - a link, or a code span that is a path from the repository's root, leads
 *   to a file, a directory, or a heading that does not exist;
 * - prose uses a term of several words that the column "Not" of
 *   `docs/glossary.md` rules out;
 * - a sentence of 15 words or more stands in two places;
 * - a row of `docs/threat-model.md` names a requirement that no spec has, or
 *   a test that its file does not;
 * - a guide for people names in bold a control that no screen has;
 * - a guide in Indonesian lacks a section, a row, a step, or a paragraph of the
 *   English one, or has one more;
 * - no page of `docs/platform-api/` names an operation of its description.
 */
import { posix } from "node:path";

import { SPEC_FILE, titlesOf } from "./lib/specs.ts";
import {
  type Finding,
  placeOf,
  read,
  report,
  type TrackedFile,
  trackedFiles,
  trackedPaths,
} from "./lib/workspace.ts";

/** Minimum length, in words, of a sentence that stands in one place only. */
const MIN_UNIQUE_SENTENCE_WORDS = 15;

/** A path the builds and the tests write, which may be absent. */
const GENERATED = /\/(?:dist|test-results)\b|\/built-/;

/** `text` with what `pattern` matches blanked, its lines kept. */
function without(pattern: RegExp, text: string): string {
  return text.replace(pattern, (match) => match.replace(/\S/g, " "));
}

/** `text` without its fenced blocks. */
function withoutBlocks(text: string): string {
  return without(/^( *)```[\s\S]*?^\1```$/gm, text);
}

/**
 * The links of `document`, and its code spans that start in a directory of
 * the repository's root or of its own, that lead to none of `known`.
 */
export function brokenReferences(
  document: TrackedFile,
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

/** The places of the headings of `document`, as links name them. */
export function anchorsOf({ path, text }: TrackedFile): string[] {
  return Array.from(
    withoutBlocks(text).matchAll(/^#+ (.+)$/gm),
    ([, heading = ""]) =>
      `${path}#${heading
        .toLowerCase()
        .replace(/[^\p{L}\p{N}_ -]/gu, "")
        .replaceAll(" ", "-")}`,
  );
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
 * The terms of several words that `glossary` defines, so that a term it
 * rules out inside one of them, as "session token" inside "candidate
 * session token", is that term.
 */
export function definedTerms(glossary: string): string[] {
  return Array.from(glossary.matchAll(/^\| ([^|\n]+?) \|/gm), ([, cell = ""]) =>
    cell.split(",").map((term) => term.replace(/\(.*\)/, "").trim()),
  )
    .flat()
    .filter((term) => term.includes(" "));
}

/**
 * The uses in `document` of one of `terms`, outside code and outside the
 * `defined` terms that hold one.
 */
export function termFindings(
  document: TrackedFile,
  terms: readonly string[],
  defined: readonly string[] = [],
): Finding[] {
  const prose = defined.reduce(
    (text, term) =>
      without(new RegExp(`\\b${RegExp.escape(term)}\\b`, "gi"), text),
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

/** The long sentences that stand in two places of `documents`. */
export function repeatedSentences(
  documents: readonly TrackedFile[],
): Finding[] {
  const places = new Map<string, string>();
  return documents.flatMap((document) =>
    Array.from(
      withoutBlocks(document.text).matchAll(/[^\n|]+?(?:[.!?](?=\s|\|)|$)/gm),
    ).flatMap(({ index, 0: matched }) => {
      const sentence = matched.trim();
      if (sentence.split(/\s+/).length < MIN_UNIQUE_SENTENCE_WORDS) {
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
 * The rows of `model`, the threat model, whose second cell names none of
 * `requirements`, or whose third names a test that its file, as `readFile`
 * gives it, does not hold.
 */
export function threatFindings(
  model: TrackedFile,
  requirements: ReadonlySet<string>,
  readFile: (path: string) => string,
): Finding[] {
  const rows = model.text.matchAll(
    /^\|[^|]+\| `specs\/([^`]+)` "([^"]+)" \|(.+)\|$/gm,
  );
  return Array.from(rows).flatMap(
    ({ index, 1: spec = "", 2: title = "", 3: cell = "" }) => {
      const place = placeOf(model, index);
      const [, test = "", path = ""] =
        /^ the test `([^`]+)` of `([^`]+)` $/.exec(cell) ?? [];
      return [
        ...(requirements.has(`${spec}#${title}`)
          ? []
          : [
              { place, message: `specs/${spec} has no requirement "${title}"` },
            ]),
        ...(test !== "" && readFile(path).includes(test)
          ? []
          : [{ place, message: `the row names no test: ${cell.trim()}` }]),
      ];
    },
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

/**
 * The names in bold of `guide`, a guide for people, that `strings`, the
 * texts of the interfaces, do not hold; "…" stands in a name for what the
 * screen fills in.
 */
export function unknownControls(
  guide: TrackedFile,
  strings: string,
): Finding[] {
  const shown = strings.replace(/\s+/g, " ");
  return Array.from(guide.text.matchAll(/\*\*([^*\n]+)\*\*/g))
    .filter(
      ([, name = ""]) =>
        !name.split("…").every((part) => shown.includes(part.trim())),
    )
    .map(({ index, 0: name }) => ({
      place: placeOf(guide, index),
      message: `no screen shows ${name}`,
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
  original: TrackedFile,
  translation: TrackedFile,
): Finding[] {
  const sectionsOf = ({ text }: TrackedFile) => text.split(/^(?=#+ )/m);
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
  const startIn = (file: TrackedFile, sections: readonly string[]) =>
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
  const documents = trackedFiles(/^(?!openspec\/).*\.md$/);
  const known = new Set([
    ...trackedPaths().flatMap((path) =>
      path.split("/").map((_, end, parts) => parts.slice(0, end + 1).join("/")),
    ),
    ...documents.flatMap(anchorsOf),
  ]);
  const glossary = read("docs/glossary.md");
  const terms = ruledOutTerms(glossary);
  const defined = definedTerms(glossary);
  const guide = trackedFiles(/^docs\/platform-api\/.*\.md$/);
  const strings = trackedFiles(
    /^packages\/[^/]+\/src\/(?:.*\/)?locales\/.*\.ts$/,
  )
    .map(({ text }) => text)
    .join("\n");
  report([
    ...trackedFiles(/\.id\.md$/).flatMap((translation) => {
      const path = translation.path.replace(".id.md", ".md");
      const original = { path, text: read(path) };
      return [
        ...unknownControls(original, strings),
        ...unknownControls(translation, strings),
        ...translationFindings(original, translation),
      ];
    }),
    ...documents.flatMap((document) => [
      ...brokenReferences(document, known),
      ...(document.path === "docs/glossary.md"
        ? []
        : termFindings(document, terms, defined)),
      ...(document.path === "docs/threat-model.md"
        ? threatFindings(
            document,
            titlesOf("Requirement", trackedFiles(SPEC_FILE)),
            read,
          )
        : []),
    ]),
    ...repeatedSentences(documents),
    ...unnamedOperations(
      "docs/platform-api/openapi.json",
      read("docs/platform-api/openapi.json"),
      guide.map(({ text }) => text).join("\n"),
    ),
  ]);
}
