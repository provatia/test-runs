import type { ResponseId } from "@provatia/kernel-client";
import { expect, test } from "vitest";

import type { ResponseDeclaration } from "../../../src/index.ts";
import {
  textResponse,
  typedStrings,
} from "../../../src/interactions/text-response.ts";

/** The declaration of `RESPONSE` with `cardinality` and `baseType`. */
function declared(
  cardinality: ResponseDeclaration["cardinality"],
  baseType?: ResponseDeclaration["baseType"],
): ResponseDeclaration {
  return { identifier: "RESPONSE" as ResponseId, cardinality, baseType };
}

test("a string response holds the text as typed, and no text is NULL", () => {
  const string = declared("single", "string");
  expect(textResponse(["  Olympus Mons "], string, 10)).toEqual({
    base: { string: "  Olympus Mons " },
  });
  expect(textResponse([""], string, 10)).toEqual({ base: null });
});

test("an integer is read in the number base the interaction declares, and text that is no integer of it is NULL", () => {
  const integer = declared("single", "integer");
  expect(textResponse([" 0687 "], integer, 10)).toEqual({
    base: { integer: 687 },
  });
  expect(textResponse(["-ff"], integer, 16)).toEqual({
    base: { integer: -255 },
  });
  expect(textResponse(["12"], integer, 2)).toEqual({ base: null });
  expect(textResponse(["6.5"], integer, 10)).toEqual({ base: null });
  expect(textResponse(["9007199254740993"], integer, 10)).toEqual({
    base: null,
  });
});

test("a float is read as an xs:double writes it, one that is not finite as its lexical form", () => {
  const float = declared("single", "float");
  expect(textResponse(["3.70"], float, 10)).toEqual({ base: { float: 3.7 } });
  expect(textResponse(["1.5e3"], float, 10)).toEqual({
    base: { float: 1500 },
  });
  expect(textResponse(["-INF"], float, 10)).toEqual({
    base: { float: "-INF" },
  });
  expect(textResponse(["3,70"], float, 10)).toEqual({ base: null });
});

test("a record holds the text as its stringValue", () => {
  expect(textResponse(["3.70"], declared("record"), 10)).toEqual({
    record: [{ name: "stringValue", base: { string: "3.70" } }],
  });
  expect(textResponse([""], declared("record"), 10)).toEqual({
    record: null,
  });
});

test("a container holds a value for each string typed, and NULL when a string is no value of its base type", () => {
  const strings = declared("ordered", "string");
  expect(textResponse(["Phobos", "", "Deimos"], strings, 10)).toEqual({
    list: { string: ["Phobos", "Deimos"] },
  });
  expect(textResponse(["", ""], strings, 10)).toEqual({ list: null });
  expect(
    textResponse(["4", "four"], declared("multiple", "integer"), 10),
  ).toEqual({ list: null });
});

test("the strings typed are reported as they are for the response a string-identifier names", () => {
  expect(typedStrings(["0687"], declared("single", "string"))).toEqual({
    base: { string: "0687" },
  });
  expect(typedStrings([""], declared("single", "string"))).toEqual({
    base: null,
  });
});
