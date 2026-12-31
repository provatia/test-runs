/**
 * Prints the schemas of an OpenAPI 3.1 description as TypeScript types, each
 * exported under its name, with what the description says of it and of its
 * members. It refuses a keyword that it does not know, so that no type says
 * less than its schema unseen.
 *
 * Usage: `node scripts/generate-api-types.ts <description>`, whose path is
 * relative to the working directory, in the build of the package that holds
 * the types.
 */
import { readFileSync } from "node:fs";

/** The types of JSON Schema. */
type JsonType =
  "array" | "boolean" | "integer" | "null" | "number" | "object" | "string";

/** A schema, in the keywords that its type states. */
interface Schema {
  readonly description?: string;
  readonly $ref?: string;
  readonly allOf?: readonly Schema[];
  readonly oneOf?: readonly Schema[];
  readonly anyOf?: readonly Schema[];
  readonly enum?: readonly unknown[];
  readonly type?: JsonType | readonly JsonType[];
  readonly items?: Schema;
  readonly properties?: Readonly<Record<string, Schema>>;
  readonly required?: readonly string[];
  readonly additionalProperties?: Schema | boolean;
}

/** The keywords known, whatever the type of the value. */
const KEYWORDS = [
  ["$ref", "allOf", "oneOf", "anyOf", "enum", "type"],
  // Notes, and limits that no type states and the API checks.
  ["description", "default", "example", "format", "pattern"],
  ["minimum", "exclusiveMinimum", "maximum", "multipleOf"],
  ["minLength", "maxLength", "minItems", "maxItems", "uniqueItems"],
  ["minProperties", "maxProperties", "propertyNames"],
];

/** Those known beside one type alone. */
const KEYWORDS_OF: Readonly<Partial<Record<JsonType, readonly string[]>>> = {
  array: ["items"],
  object: ["properties", "required", "additionalProperties"],
};

/** What the description says of `schema`, as the comment of its type. */
function commentOf({ description }: Schema): string {
  return description === undefined
    ? ""
    : `/** ${description.replaceAll("*/", "*\\/")} */\n`;
}

/** The type of the values that `schema`, which stands at `place`, allows. */
function typeOf(schema: Schema | boolean, place: string): string {
  if (typeof schema === "boolean") {
    return schema ? "unknown" : "never";
  }
  const types = [schema.type ?? []].flat();
  const known = [...KEYWORDS, ...types.map((type) => KEYWORDS_OF[type])].flat();
  const strange = Object.keys(schema).find((word) => !known.includes(word));
  if (strange !== undefined) {
    throw new Error(`${place}: no type is written of the keyword ${strange}`);
  }

  const { properties, required = [], additionalProperties } = schema;
  const members = Object.entries(properties ?? {}).map(([name, member]) => {
    // The API always states a member with a default, though a request may
    // leave it out.
    const optional = required.includes(name) || "default" in member ? "" : "?";
    const type = typeOf(member, `${place}.${name}`);
    return `${commentOf(member)}readonly ${JSON.stringify(name)}${optional}: ${type};`;
  });
  if (properties === undefined || additionalProperties) {
    const type = typeOf(additionalProperties ?? true, `${place}.*`);
    members.push(`readonly [name: string]: ${type};`);
  }
  const written: Readonly<Record<JsonType, string>> = {
    array: `readonly (${typeOf(schema.items ?? true, `${place}[]`)})[]`,
    boolean: "boolean",
    integer: "number",
    null: "null",
    number: "number",
    object: `{\n${members.join("\n")}\n}`,
    string: "string",
  };

  const each = (schemas: readonly Schema[] = []) =>
    schemas.map((one) => typeOf(one, place));
  // A value is of one type of each of these unions. A reference to anything
  // but a schema stays as it is, which TypeScript refuses.
  const unions = [
    schema.$ref?.replace("#/components/schemas/", "") ?? [],
    ...each(schema.allOf),
    each(schema.oneOf),
    each(schema.anyOf),
    schema.enum?.map((value) => JSON.stringify(value)) ??
      types.map((type) => written[type]),
  ]
    .map((union) => [union].flat().join(" | "))
    .filter((union) => union !== "");
  return unions.length > 1
    ? unions.map((union) => `(${union})`).join(" & ")
    : (unions[0] ?? "unknown");
}

/** The types of the schemas of `description`. */
export function apiTypes(description: {
  readonly components: { readonly schemas: Readonly<Record<string, Schema>> };
}): string {
  return Object.entries(description.components.schemas)
    .map(
      ([name, schema]) =>
        `${commentOf(schema)}export type ${name} = ${typeOf(schema, name)};\n`,
    )
    .join("\n");
}

if (import.meta.main) {
  const [path] = process.argv.slice(2);
  if (path === undefined) {
    console.error("Usage: node scripts/generate-api-types.ts <description>");
    process.exit(2);
  }
  process.stdout.write(
    apiTypes(JSON.parse(readFileSync(path, "utf8")) as never),
  );
}
