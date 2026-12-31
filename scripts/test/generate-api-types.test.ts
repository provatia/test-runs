import { expect, test } from "vitest";

import { apiTypes } from "../generate-api-types.ts";

/** The types of a description that holds `schema` alone, as `A`. */
function typesOf(schema: object): string {
  return apiTypes({ components: { schemas: { A: schema } } });
}

test.each([
  [{ type: "string", maxLength: 3 }, "string"],
  [{ type: ["integer", "null"] }, "number | null"],
  [{ type: "string", enum: ["a", "b"] }, '"a" | "b"'],
  [{ $ref: "#/components/schemas/B" }, "B"],
  [
    { type: "array", items: { type: "array" } },
    "readonly (readonly (unknown)[])[]",
  ],
  [{ oneOf: [{ type: "null" }, { type: "boolean" }] }, "null | boolean"],
  [
    {
      allOf: [
        { $ref: "#/components/schemas/B" },
        { anyOf: [{ type: "string" }, {}] },
      ],
    },
    "(B) & (string | unknown)",
  ],
  [{ type: "object" }, "{\nreadonly [name: string]: unknown;\n}"],
  [
    { type: "object", additionalProperties: { type: "number" } },
    "{\nreadonly [name: string]: number;\n}",
  ],
  [
    {
      type: "object",
      required: ["a"],
      properties: { a: { type: "null" } },
      additionalProperties: true,
    },
    '{\nreadonly "a": null;\nreadonly [name: string]: unknown;\n}',
  ],
  [
    {
      type: "object",
      required: ["a"],
      properties: {
        a: { type: "string" },
        b: { type: "string" },
        c: { type: "string", default: "" },
      },
      additionalProperties: false,
    },
    '{\nreadonly "a": string;\nreadonly "b"?: string;\nreadonly "c": string;\n}',
  ],
])("the type of %j is %s", (schema, type) => {
  expect(typesOf(schema)).toBe(`export type A = ${type};\n`);
});

test("a type and its members say what the description says of them", () => {
  const types = typesOf({
    description: "Ends in */.",
    type: "object",
    properties: { a: { description: "A member.", type: "string" } },
  });
  expect(types).toBe(
    '/** Ends in *\\/. */\nexport type A = {\n/** A member. */\nreadonly "a"?: string;\n};\n',
  );
});

test.each([
  [{ const: "a" }, "A.b[]: no type is written of the keyword const"],
  [{ properties: {} }, "A.b[]: no type is written of the keyword properties"],
])("the schema %j is refused, and its place named", (items, message) => {
  const schema = {
    type: "object",
    properties: { b: { type: "array", items } },
  };
  expect(() => typesOf(schema)).toThrow(message);
});
