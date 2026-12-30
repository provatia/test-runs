import type { QtiValue } from "@provatia/kernel-client";
import { expect, test } from "vitest";

import { isSame } from "../src/same-response.ts";

/** The number a text entry took as `text`, and the kernel derived from it. */
const typed = (text: string, value: number): QtiValue => ({
  record: [
    { name: "stringValue", base: { string: text } },
    { name: "floatValue", base: { float: value } },
  ],
});

test.for<[string, QtiValue, QtiValue]>([
  [
    "a text entry's record, of which the kernel derives the other fields",
    { record: [{ name: "stringValue", base: { string: "3.70" } }] },
    typed("3.70", 3.7),
  ],
  [
    "a record without a string value",
    { record: [{ name: "count", base: { integer: 3 } }] },
    { record: [{ name: "count", base: { integer: 3 } }] },
  ],
  [
    "strings of which one is empty",
    { list: { string: ["Phobos", "", "Deimos"] } },
    { list: { string: ["Phobos", "Deimos"] } },
  ],
  ["an empty string and none", { base: { string: "" } }, { base: null }],
])("%s: the same", ([, given, recorded]) => {
  expect(isSame(given, recorded)).toBe(true);
});

/** The file `name`, which the kernel keeps under `id`. */
const kept = (name: string, id: string): QtiValue => ({
  base: { file: { name, mime: "application/pdf", id } },
});

test.for<[string, QtiValue | undefined, QtiValue | undefined]>([
  ["no response and one", undefined, { base: { identifier: "A" } }],
  ["no response and none", undefined, undefined],
  ["two files of one name", kept("a.pdf", "f1"), kept("a.pdf", "f2")],
  [
    "records of other texts of one number",
    typed("3.7", 3.7),
    typed("3.70", 3.7),
  ],
  [
    "records of other fields",
    { record: [{ name: "count", base: { integer: 3 } }] },
    { record: [{ name: "count", base: { integer: 4 } }] },
  ],
  [
    "the same choices in another order",
    { list: { identifier: ["A", "B"] } },
    { list: { identifier: ["B", "A"] } },
  ],
])("%s: not the same", ([, given, recorded]) => {
  expect(isSame(given, recorded)).toBe(false);
});
