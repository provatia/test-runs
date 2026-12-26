import { expect, test } from "vitest";

import AUTHORING from "../../../../../crates/provatia-authoring/src/questions/direction.rs?raw";
import { directionOf } from "../../../src/content/direction.ts";

const LETTERS = Array.from("abcdefghijklmnopqrstuvwxyz");

/** `codes`, each followed by each letter. */
function longer(codes: readonly string[]): string[] {
  return codes.flatMap((code) => LETTERS.map((letter) => code + letter));
}

/** Each code of two letters that ISO 639 can give a language. */
const CODES = longer(LETTERS);

/** What the assessment platform holds in its table `name`, in order. */
function table(name: string): string[] {
  const [, held = ""] = AUTHORING.split(`const ${name}: `);
  const [, entries = ""] = held.split("];")[0]?.split("= [") ?? [];
  return Array.from(entries.matchAll(/"(\w+)"/g), ([, entry = ""]) => entry);
}

/** Those of `tags` that run from right to left, in order. */
function rightToLeft(tags: Iterable<string>): string[] {
  return [...tags].filter((tag) => directionOf(tag) === "rtl").sort();
}

/**
 * The assessment platform writes the direction of its language on a document,
 * for players that infer none, by tables of its own. A language of three
 * letters that they lack is not told here: the browser knows the scripts of
 * some two hundred of which CLDR has no locale.
 */
test("a language runs from right to left where the assessment platform writes it so", () => {
  const scripts = table("RIGHT_TO_LEFT_SCRIPTS");
  const likely = [...CODES, ...longer(CODES)].map((code) =>
    (new Intl.Locale(code).maximize().script ?? "").toLowerCase(),
  );
  const known = new Set([...likely, ...scripts]);
  known.delete("");
  expect(rightToLeft([...known].map((script) => `und-${script}`))).toEqual(
    scripts.map((script) => `und-${script}`),
  );

  const languages = table("RIGHT_TO_LEFT_LANGUAGES");
  expect(rightToLeft(languages)).toEqual(languages);
  // The staff interface offers the languages with a code of two letters.
  const offered = CODES.filter(
    (code) => Intl.getCanonicalLocales(code)[0] === code,
  );
  expect(rightToLeft(offered)).toEqual(
    languages.filter((language) => language.length === 2),
  );
});
