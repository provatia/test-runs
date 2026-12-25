import type { QtiValue } from "@provatia/kernel-client";

import type { ResponseDeclaration } from "../content/response-declaration.js";
import { responseOf } from "../content/response-values.js";

/** The lexical form of an `xs:double`, QTI's float, trimmed. */
const DOUBLE = /^([+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?|-?INF|NaN)$/;

/** The digits of the number bases from 2 to 36, in order of value. */
const DIGITS = "0123456789abcdefghijklmnopqrstuvwxyz";

/** The characters XHTML escapes in text, with their references. */
const XHTML_ESCAPES: Readonly<Record<string, string>> = {
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
};

/**
 * The integer that `text` writes in the number base `base`, from 2 to 36,
 * or `undefined` for text that is not one, one a JavaScript number does
 * not hold exactly, or another base.
 */
function integerOf(text: string, base: number): number | undefined {
  if (!Number.isInteger(base) || base < 2 || base > DIGITS.length) {
    return undefined;
  }
  const written = new RegExp(`^[+-]?[${DIGITS.slice(0, base)}]+$`, "i");
  if (!written.test(text)) {
    return undefined;
  }
  const value = Number.parseInt(text, base);
  return Number.isSafeInteger(value) ? value : undefined;
}

/**
 * The value of the base type of `declaration` that the candidate's text
 * `text` gives: the text itself for a string, the number it writes for an
 * integer, in the number base `base`, or for a float, and `undefined` for
 * text that is not such a number.
 */
function valueOf(
  text: string,
  declaration: ResponseDeclaration,
  base: number,
): string | number | undefined {
  switch (declaration.baseType) {
    case "integer":
      return integerOf(text.trim(), base);
    case "float": {
      const trimmed = text.trim();
      if (!DOUBLE.test(trimmed)) {
        return undefined;
      }
      // A float that is not finite is bound as its lexical form (INT-002).
      const value = Number(trimmed.replace("INF", "Infinity"));
      return Number.isFinite(value) ? value : trimmed;
    }
    default:
      return text;
  }
}

/**
 * The response that the strings the candidate typed, `texts`, give to the
 * response `declaration` of a text entry or an extended text interaction
 * with the number base `base`. Empty strings are no response. A record
 * holds the first string as its `stringValue`, from which the kernel
 * derives its other fields (INT-039); a container holds a value for each
 * string; and the response is NULL when it has no string, or when a string
 * is not a number of a numeric base type.
 */
export function textResponse(
  texts: readonly string[],
  declaration: ResponseDeclaration,
  base: number,
): QtiValue {
  const given = texts.filter((text) => text !== "");
  if (declaration.cardinality === "record") {
    const [text] = given;
    return {
      record:
        text === undefined
          ? null
          : [{ name: "stringValue", base: { string: text } }],
    };
  }
  const values = given.map((text) => valueOf(text, declaration, base));
  const baseType = declaration.baseType ?? "string";
  return responseOf(
    values.includes(undefined) ? [] : values,
    baseType,
    declaration.cardinality,
  );
}

/**
 * The response of the string response a text interaction's
 * `string-identifier` names: the strings typed, `texts`, as they are, for
 * the `declaration` of that response.
 */
export function typedStrings(
  texts: readonly string[],
  declaration: ResponseDeclaration,
): QtiValue {
  return responseOf(
    texts.filter((text) => text !== ""),
    "string",
    declaration.cardinality,
  );
}

/**
 * The XHTML that the text the candidate typed, `text`, marks up, for an
 * extended text interaction of the format `xhtml`: each run of lines
 * between blank lines a paragraph, `p`, and each other line feed a line
 * break, `br`, with `&`, `<`, and `>` escaped.
 */
export function xhtmlOf(text: string): string {
  return text
    .split(/\n\s*\n/)
    .map(
      (paragraph) =>
        `<p>${paragraph
          .replaceAll(/[&<>]/g, (character) => XHTML_ESCAPES[character] ?? "")
          .replaceAll("\n", "<br/>")}</p>`,
    )
    .join("");
}

/**
 * The text `xhtml`, a response {@link xhtmlOf} wrote, shows the candidate
 * again: each paragraph's text, a line break as a line feed, and a blank
 * line between paragraphs. The markup is parsed in a document of its own,
 * which runs no script.
 */
export function textOfXhtml(xhtml: string): string {
  const body = new DOMParser().parseFromString(xhtml, "text/html").body;
  for (const lineBreak of body.querySelectorAll("br")) {
    lineBreak.replaceWith("\n");
  }
  const paragraphs = [...body.querySelectorAll("p")];
  return paragraphs.length === 0
    ? body.textContent
    : paragraphs.map((paragraph) => paragraph.textContent).join("\n\n");
}
