import type { QtiValue } from "@provatia/kernel-client";

import { localeOf } from "../accessibility/languages.js";
import type { ResponseDeclaration } from "../content/response-declaration.js";
import { responseOf } from "../content/response-values.js";

/** The lexical form of an `xs:double`, QTI's float, trimmed. */
const DOUBLE = /^([+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?|-?INF|NaN)$/;

/** A decimal whose mark stands where one that marks thousands would. */
const ONE_MARK_OF_THOUSANDS = /^[+-]?[1-9]\d{0,2}([.,])\d{3}$/;

/**
 * The ways to write a number whose text a question compares, after its sign:
 * with its decimals after a comma, and after a point, its thousands parted by
 * the other of the two, by a space, or by the Arabic mark; whole, where a
 * point or a comma parts thousands if it stands twice; and without a digit
 * before its decimals.
 */
const NUMBERS_AS_TEXT = [
  /^\d+([.\s\u066c]\s*(\d{3})+)*,\d*$/,
  /^\d+([,\s\u066c]\s*(\d{3})+)*[.\u066b]\d*$/,
  /^\d+([\s\u066c]\s*(\d{3})+)*$/,
  /^\d{1,3}(\.\d{3}){2,}$/,
  /^\d{1,3}(,\d{3}){2,}$/,
  /^[.,\u066b]\d+$/,
];

/**
 * The forms of full width, the digits of Arabic, and those of Persian and
 * Urdu, each run with how far it stands behind its characters in ASCII.
 */
const BEHIND_ASCII = [
  [/[\uff01-\uff5e]/g, 0xfee0],
  [/[\u0660-\u0669]/g, 0x0630],
  [/[\u06f0-\u06f9]/g, 0x06c0],
] as const;

/** The sign of a number, which a phone may type as a dash, and a space after it. */
const MINUS = /^[-\u2010-\u2015\u2212\uff0d]\s*/;

/** The digits of the number bases from 2 to 36, in order of value. */
const DIGITS = "0123456789abcdefghijklmnopqrstuvwxyz";

/** The characters XHTML escapes in text, with their references. */
const XHTML_ESCAPES: Readonly<Record<string, string>> = {
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
};

/**
 * What a candidate typed for a number, `text`, without white space around it,
 * and with a hyphen alone for its minus sign.
 */
function writtenNumber(text: string): string {
  return text.trim().replace(MINUS, "-");
}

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
  const written = writtenNumber(text);
  switch (declaration.baseType) {
    case "integer":
      return integerOf(written, base);
    case "float": {
      if (!DOUBLE.test(written)) {
        return undefined;
      }
      // A float that is not finite is bound as its lexical form (INT-002).
      const value = Number(written.replace("INF", "Infinity"));
      return Number.isFinite(value) ? value : written;
    }
    default:
      return text;
  }
}

/** Whether text in `language` may mark thousands with `mark`, as in "1.500". */
function marksThousandsBy(mark: string, language: string): boolean {
  const locale = localeOf(language);
  return (
    locale !== undefined &&
    new Intl.NumberFormat(locale).format(1_000_000).includes(mark)
  );
}

/** The text `typed` for a number, its digits and full-width forms in ASCII. */
function inAscii(typed: string): string {
  return BEHIND_ASCII.reduce(
    (text, [characters, distance]) =>
      text.replaceAll(characters, (character) =>
        String.fromCharCode(character.charCodeAt(0) - distance),
      ),
    writtenNumber(typed),
  );
}

/** Whether the text `typed` is a number to a question that compares it. */
export function isNumberAsText(typed: string): boolean {
  const unsigned = inAscii(typed).replace(/^[+-]\s*/, "");
  return NUMBERS_AS_TEXT.some((way) => way.test(unsigned));
}

/**
 * The two numbers that `typed` may stand for where one of `languages` marks
 * thousands with the one mark that stands in it, a point or, where the field
 * `takesComma` before decimals, a comma: the whole one and the decimal, each
 * written so that it stands for no other, as 1500 and 1.5 for "1.500", 3142
 * and 3.1420 for "3.142". `undefined` for a text that stands for one number,
 * or for none.
 */
export function twoNumbers(
  typed: string,
  languages: readonly string[],
  takesComma = false,
): readonly [whole: string, decimal: string] | undefined {
  const text = inAscii(typed);
  const mark = ONE_MARK_OF_THOUSANDS.exec(text)?.[1];
  if (
    mark === undefined ||
    (mark === "," && !takesComma) ||
    !languages.some((language) => marksThousandsBy(mark, language))
  ) {
    return undefined;
  }
  const decimal = String(Number(text.replace(mark, ".")));
  return [
    text.replace(mark, ""),
    ONE_MARK_OF_THOUSANDS.test(decimal) ? `${decimal}0` : decimal,
  ];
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
