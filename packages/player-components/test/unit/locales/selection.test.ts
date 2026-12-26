import { expect, test } from "vitest";

import { loadLocale, shippedLanguage } from "../../../src/index.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";

/**
 * What serves as a place, a count, a score, and a text, 2, and as the numbers
 * of an item of several questions, 1 to 2.
 */
const TWO = { first: 1, last: 2, valueOf: () => 2, toString: () => "2" };

/**
 * Every string under `value`, by its path below `path`, such as
 * `save.reasons.closed`: a function's string is the one it gives when each
 * of its arguments is `TWO`.
 */
function stringsByPath(value: unknown, path = ""): [string, string][] {
  if (typeof value === "string") {
    return [[path, value]];
  }
  if (typeof value === "function") {
    const text: unknown = (value as (...places: unknown[]) => unknown)(
      ...Array<unknown>(value.length).fill(TWO),
    );
    return stringsByPath(Array.isArray(text) ? text.join("") : text, path);
  }
  if (typeof value === "object" && value !== null) {
    return Object.entries(value).flatMap(([name, member]) =>
      stringsByPath(member, path === "" ? name : `${path}.${name}`),
    );
  }
  throw new Error(`${path} is neither a string, a function, nor a group`);
}

test("the first language with a shipped locale is chosen, else English", () => {
  expect(shippedLanguage(["id"])).toBe("id");
  expect(shippedLanguage(["jv", "id", "en"])).toBe("id");
  expect(shippedLanguage(["ja"])).toBe("en");
  expect(shippedLanguage([])).toBe("en");
});

test("a language tag finds the locale of a shorter tag, as the lookup of RFC 4647 does, ignoring case", () => {
  expect(shippedLanguage(["ID-id"])).toBe("id");
  expect(shippedLanguage(["id-Latn-ID"])).toBe("id");
  expect(shippedLanguage(["id-x-exam"])).toBe("id");
  expect(shippedLanguage(["ja-x-id"])).toBe("en");
});

test("the locale of the chosen language loads, English among the code loaded first and Indonesian with a part of its own", async () => {
  expect(await loadLocale(["ja", "en"])).toBe(ENGLISH);
  expect(await loadLocale(["jv", "id"])).toBe(INDONESIAN);
  expect(await loadLocale(["ja"])).toBe(ENGLISH);
});

test("the Indonesian locale gives every interface string in a wording of its own", () => {
  const english = new Map(stringsByPath(ENGLISH.strings));
  const indonesian = new Map(stringsByPath(INDONESIAN.strings));
  expect([...indonesian.keys()]).toEqual([...english.keys()]);
  for (const [path, text] of indonesian) {
    expect(text, path).not.toBe("");
    expect(text, path).not.toBe(english.get(path));
  }
});
