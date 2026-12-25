/**
 * Reports what an API description promises and which test asks for it: each
 * status and problem code of each operation, each header field and member of
 * an answer, and each parameter and member of a request, as tab-separated
 * values, with the promises that no test asks for first.
 *
 * The tests record their exchanges in the file that
 * PROVATIA_RECORDED_EXCHANGES names, an absolute path. Each checks its answers
 * against the description too, so an answer that the description leaves out,
 * and a required member or a promised header field that is missing, fails its
 * test already.
 *
 * Usage: node scripts/report-api-coverage.ts <description> <recording>...
 */
import { readFileSync } from "node:fs";

import { read } from "./lib/workspace.ts";

/** A schema of a description, as far as the report reads it. */
interface Schema {
  readonly $ref?: string;
  readonly properties?: Record<string, Schema>;
  readonly required?: readonly string[];
  readonly additionalProperties?: Schema | boolean;
  readonly items?: Schema;
  readonly allOf?: readonly Schema[];
  readonly oneOf?: readonly Schema[];
  readonly enum?: readonly string[];
}

/** The body of a request or an answer, by its media types. */
type Content = Record<string, { readonly schema?: Schema }>;

/** An operation of a description, as far as the report reads it. */
interface Operation {
  readonly parameters?: readonly {
    readonly name: string;
    readonly in: string;
  }[];
  readonly requestBody?: { readonly content: Content };
  readonly responses: Record<
    string,
    {
      readonly description: string;
      readonly headers?: Record<string, unknown>;
      readonly content?: Content;
    }
  >;
}

/** An OpenAPI description, as far as the report reads it. */
export interface Description {
  readonly paths: Record<string, Record<string, Operation>>;
  readonly components: { readonly schemas: Record<string, Schema> };
}

/** An exchange, as `provatia-service-testing` records it. */
export interface Exchange {
  readonly test: string | null;
  readonly operation: string;
  readonly status: string;
  readonly code: unknown;
  readonly parameters: readonly string[];
  readonly fields: readonly string[];
  readonly sent: readonly string[] | null;
  readonly headers: readonly string[];
  readonly answered: readonly string[] | null;
}

/** Something a description promises of an operation, and the tests that ask. */
export interface Promised {
  readonly operation: string;
  readonly what: string;
  readonly tests: readonly string[];
}

/**
 * The pointer of each member of `schema`, with `*` for an element of an array
 * and for a member whose name the schema leaves open. A schema within itself
 * is read once.
 */
function members(
  schema: Schema,
  schemas: Record<string, Schema>,
  within: readonly string[] = [],
): string[] {
  if (schema.$ref !== undefined) {
    const name = schema.$ref.slice("#/components/schemas/".length);
    const referred = schemas[name];
    return referred === undefined || within.includes(name)
      ? []
      : members(referred, schemas, [...within, name]);
  }
  const of = (part: Schema) => members(part, schemas, within);
  const below = (name: string, part: Schema) => [
    `/${name}`,
    ...of(part).map((pointer) => `/${name}${pointer}`),
  ];
  const open = schema.additionalProperties;
  return [
    ...new Set([
      ...Object.entries(schema.properties ?? {}).flatMap(([name, part]) =>
        below(name, part),
      ),
      ...(typeof open === "object"
        ? of(open).map((pointer) => `/*${pointer}`)
        : []),
      ...(schema.items === undefined
        ? []
        : of(schema.items).map((pointer) => `/*${pointer}`)),
      ...[...(schema.allOf ?? []), ...(schema.oneOf ?? [])].flatMap(of),
    ]),
  ];
}

/** Whether the pointer `found` of a body is one that `described` names. */
function names(described: string, found: string): boolean {
  const [parts, others] = [described.split("/"), found.split("/")];
  return (
    parts.length === others.length &&
    parts.every((part, place) => part === "*" || part === others[place])
  );
}

/** The members of the JSON bodies of `content`. */
function membersOf(
  content: Content | undefined,
  schemas: Record<string, Schema>,
): string[] {
  return Object.entries(content ?? {})
    .filter(([type]) => type.endsWith("json"))
    .flatMap(([, { schema }]) => members(schema ?? {}, schemas));
}

/** What `description` promises, with the tests of `exchanges` that ask. */
export function promises(
  { paths, components: { schemas } }: Description,
  exchanges: readonly Exchange[],
): Promised[] {
  const codes = new Set(schemas["Code"]?.enum);
  const of = Map.groupBy(exchanges, ({ operation }) => operation);
  return Object.entries(paths).flatMap(([route, item]) =>
    Object.entries(item).flatMap(([method, described]) => {
      const operation = `${method.toUpperCase()} ${route}`;
      const held = of.get(operation) ?? [];
      const promised = (what: string, asks: (one: Exchange) => boolean) => ({
        operation,
        what,
        tests: [
          ...new Set(held.filter(asks).map(({ test }) => test ?? "unnamed")),
        ],
      });
      const succeeded = ({ status }: Exchange) => status.startsWith("2");
      const parameters = (described.parameters ?? [])
        .filter((parameter) => parameter.in !== "path")
        .map(({ name, in: place }) =>
          promised(
            `takes ${place} ${name}`,
            (one) =>
              succeeded(one) &&
              (one.parameters.includes(name) ||
                one.fields.includes(name.toLowerCase())),
          ),
        );
      const sent = membersOf(described.requestBody?.content, schemas).map(
        (member) =>
          promised(
            `takes ${member}`,
            (one) =>
              succeeded(one) &&
              (one.sent ?? []).some((found) => names(member, found)),
          ),
      );
      const answers = Object.entries(described.responses).flatMap(
        ([status, answer]) => {
          const answered = (one: Exchange) => one.status === status;
          const named = [...answer.description.matchAll(/`([a-z_]+)`/g)]
            .map(([, code]) => code ?? "")
            .filter((code) => codes.has(code));
          return [
            promised(status, answered),
            ...[...new Set(named)].map((code) =>
              promised(
                `${status} ${code}`,
                (one) => answered(one) && one.code === code,
              ),
            ),
            ...Object.keys(answer.headers ?? {}).map((name) =>
              promised(
                `${status} with ${name}`,
                (one) =>
                  answered(one) && one.headers.includes(name.toLowerCase()),
              ),
            ),
            // The members of a problem are the same everywhere.
            ...(status.startsWith("2")
              ? membersOf(answer.content, schemas)
              : []
            ).map((member) =>
              promised(
                `${status} ${member}`,
                (one) =>
                  answered(one) &&
                  (one.answered ?? []).some((found) => names(member, found)),
              ),
            ),
          ];
        },
      );
      return [...parameters, ...sent, ...answers];
    }),
  );
}

if (import.meta.main) {
  const [description, ...recordings] = process.argv.slice(2);
  if (description === undefined || recordings.length === 0) {
    throw new Error(
      "usage: report-api-coverage.ts <description> <recording>...",
    );
  }
  const exchanges = recordings.flatMap((path) =>
    readFileSync(path, "utf8")
      .split("\n")
      .filter((line) => line !== "")
      .map((line) => JSON.parse(line) as Exchange),
  );
  const found = promises(
    JSON.parse(read(description)) as Description,
    exchanges,
  );
  const rows = found
    .toSorted(
      (one, other) =>
        Number(one.tests.length > 0) - Number(other.tests.length > 0),
    )
    .map(({ operation, what, tests }) =>
      [
        operation,
        what,
        tests.length === 0 ? "missing" : "met",
        tests.length,
        tests[0] ?? "",
      ].join("\t"),
    );
  console.log(
    ["operation\tpromise\tstate\ttests\tone of them", ...rows].join("\n"),
  );
}
