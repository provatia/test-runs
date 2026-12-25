/**
 * The planets package, `content/planets/`, which `content/README.md` describes,
 * and the items its test presents, read from its documents.
 */
import { readFileSync } from "node:fs";

/** The planets package's directory. */
export const PLANETS_PACKAGE = new URL(
  "../../../content/planets/",
  import.meta.url,
);

/** An item of the planets test. */
interface PlanetsItem {
  /** The text of its choice interaction's prompt. */
  readonly prompt: string;
  /** The identifier of its correct choice. */
  readonly correct: string;
}

/**
 * The text of the one match of `pattern` in the document at `path` of the
 * package, which holds no markup and no reference.
 */
function onlyMatch(document: string, pattern: RegExp, path: string): string {
  const matches = [...document.matchAll(pattern)];
  const [text] = matches.map((match) => match[1]);
  if (matches.length !== 1 || text === undefined) {
    throw new Error(`${path} holds not exactly one match of ${pattern.source}`);
  }
  return text;
}

/**
 * The items of the planets test, in the order of its item references, which
 * is the order a candidate meets them. The documents are read in the forms
 * the package writes them in: each item reference's `href` in double
 * quotes, and a prompt and a correct response that hold text alone. A
 * document in another form makes it throw.
 */
export function planetsItems(): readonly PlanetsItem[] {
  const read = (path: string) =>
    readFileSync(new URL(path, PLANETS_PACKAGE), "utf8");
  const references = [
    ...read("test.xml").matchAll(
      /<qti-assessment-item-ref\b[^>]*\shref="([^"]*)"/g,
    ),
  ];
  if (references.length === 0) {
    throw new Error("test.xml holds no item reference with an href");
  }
  return references.map(([, href = ""]) => {
    const item = read(href);
    return {
      prompt: onlyMatch(item, /<qti-prompt>([^<&]*)<\/qti-prompt>/g, href),
      correct: onlyMatch(
        item,
        /<qti-correct-response>\s*<qti-value>([^<&]*)<\/qti-value>\s*<\/qti-correct-response>/g,
        href,
      ),
    };
  });
}
