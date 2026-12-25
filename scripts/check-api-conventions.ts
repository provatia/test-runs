/**
 * Fails when the kernel's or the assessment platform's API description
 * breaks a naming rule of `specs/kernel/api-conventions`: a path that names
 * an act by a verb whose noun is another word, such as `suspend` for
 * `suspension`, or that creates a resource at the singular of its
 * collection ("Names in paths"); a path parameter whose name holds two
 * kinds of value ("Names of path parameters"); a member holding a time
 * whose name does not end in `_at` ("Names of times"); or a `201` of a
 * `POST` to a collection without the `Location` of what it created
 * ("Location of a creation"); or a `PATCH` without a required `If-Match`,
 * its `412` and `428`, and an `ETag` on its `200` and on that of the `GET`
 * of its path ("Changes made on what was read").
 */
import { type Finding, read, report } from "./lib/workspace.ts";

/** The committed API descriptions. */
const DESCRIPTIONS = [
  "docs/kernel-api/openapi.json",
  "docs/platform-api/openapi.json",
];

/**
 * Verbs whose noun names an act of either API, or named one before: a
 * verb spelled as its noun, such as `close` or `release`, is that noun.
 */
const VERBS = new Map([
  ["activate", "activation"],
  ["adjudicate", "adjudication"],
  ["admit", "admission"],
  ["assemble", "assembly"],
  ["choose", "choice"],
  ["confirm", "confirmation"],
  ["correct", "correction"],
  ["deactivate", "deactivation"],
  ["enroll", "enrollment"],
  ["erase", "erasure"],
  ["observe", "observation"],
  ["publish", "publication"],
  ["refuse", "refusal"],
  ["reinstate", "reinstatement"],
  ["rescore", "rescoring"],
  ["reserve", "reservation"],
  ["resume", "resumption"],
  ["revoke", "revocation"],
  ["submit", "submission"],
  ["suspend", "suspension"],
  ["terminate", "termination"],
  ["withdraw", "withdrawal"],
]);

/** A schema of a description, as far as the checks read it. */
interface Schema {
  readonly format?: string;
  readonly properties?: Record<string, Schema>;
}

/**
 * The paths of `description`, a JSON text, that a verb names, or whose
 * `POST` creates at the singular of a collection beside it.
 */
export function apiNameFindings(path: string, description: string): Finding[] {
  const { paths } = JSON.parse(description) as {
    paths: Record<string, Record<string, unknown>>;
  };
  const routes = Object.keys(paths);
  const verbs = routes.flatMap((route) =>
    route
      .split(/[/-]/)
      .filter((word) => VERBS.has(word))
      .map((word) => ({
        place: `${path} ${route}`,
        message: `${word} is a verb; name the act ${String(VERBS.get(word))}`,
      })),
  );
  const singulars = routes
    .filter((route) => paths[route]?.["post"] !== undefined)
    .flatMap((route) => {
      const plural = route.replace(/y$/, "ie") + "s/";
      return routes.some((other) => other.startsWith(plural))
        ? [
            {
              place: `${path} ${route}`,
              message: `a creation is a POST to the collection, ${plural}`,
            },
          ]
        : [];
    });
  return [...verbs, ...singulars];
}

/** The members of `description`, a JSON text, that hold a time without `_at`. */
export function timeNameFindings(path: string, description: string): Finding[] {
  const findings: Finding[] = [];
  JSON.parse(description, (_, value: unknown) => {
    const { properties } = (value ?? {}) as Schema;
    if (typeof properties === "object") {
      for (const [name, member] of Object.entries(properties)) {
        if (member.format === "date-time" && !name.endsWith("_at")) {
          findings.push({
            place: `${path} ${name}`,
            message: "a member holding a time is named <what happens>_at",
          });
        }
      }
    }
    return value;
  });
  return findings;
}

/** A parameter of an operation, as far as the checks read it. */
interface Parameter {
  readonly name: string;
  readonly in: string;
  readonly required?: boolean;
  readonly schema?: unknown;
}

/** An operation of a description, as far as the checks read it. */
interface Operation {
  readonly parameters?: readonly Parameter[];
  readonly responses?: Record<string, { readonly headers?: object }>;
}

/**
 * The path parameters of `description`, a JSON text, whose name holds
 * values of two schemas, as `{item}` an item's identifier and its key.
 */
export function parameterNameFindings(
  path: string,
  description: string,
): Finding[] {
  const { paths } = JSON.parse(description) as {
    paths: Record<string, Record<string, Operation>>;
  };
  const schemas = new Map<string, Set<string>>();
  for (const item of Object.values(paths)) {
    for (const operation of Object.values(item)) {
      for (const parameter of operation.parameters ?? []) {
        if (parameter.in === "path") {
          const held = schemas.get(parameter.name) ?? new Set<string>();
          held.add(JSON.stringify(parameter.schema));
          schemas.set(parameter.name, held);
        }
      }
    }
  }
  return [...schemas]
    .filter(([, held]) => held.size > 1)
    .map(([name]) => ({
      place: `${path} {${name}}`,
      message: "a path parameter's name holds one kind of value",
    }));
}

/**
 * The `POST`s of `description`, a JSON text, to a collection whose members
 * a `GET` reads, whose `201` names no `Location`.
 */
export function locationFindings(path: string, description: string): Finding[] {
  const { paths } = JSON.parse(description) as {
    paths: Record<string, Record<string, Operation>>;
  };
  const readMembers = new Set(
    Object.entries(paths)
      .filter(([, item]) => item["get"] !== undefined)
      .map(([route]) => route.replace(/\/\{[^/}]+\}$/, "/{}")),
  );
  return Object.entries(paths)
    .filter(
      ([route, item]) =>
        readMembers.has(`${route}/{}`) &&
        item["post"]?.responses?.["201"] !== undefined &&
        !Object.hasOwn(item["post"].responses["201"].headers ?? {}, "Location"),
    )
    .map(([route]) => ({
      place: `${path} ${route}`,
      message: "the 201 of a creation names what it created in Location",
    }));
}

/**
 * The `PATCH`es of `description`, a JSON text, that are not made on what
 * was read: without a required `If-Match`, a `412`, or a `428`, or whose
 * `200`, or that of the `GET` of the path, names no `ETag`.
 */
export function conditionalChangeFindings(
  path: string,
  description: string,
): Finding[] {
  const { paths } = JSON.parse(description) as {
    paths: Record<string, Record<string, Operation>>;
  };
  return Object.entries(paths).flatMap(([route, item]) => {
    const change = item["patch"];
    if (change === undefined) {
      return [];
    }
    const tagged = (operation: Operation | undefined) =>
      Object.hasOwn(operation?.responses?.["200"]?.headers ?? {}, "ETag");
    const faults = [
      ...((change.parameters ?? []).some(
        (parameter) =>
          parameter.in === "header" &&
          parameter.name === "If-Match" &&
          parameter.required === true,
      )
        ? []
        : ["a required If-Match"]),
      ...["412", "428"].filter(
        (status) => change.responses?.[status] === undefined,
      ),
      ...(tagged(change) ? [] : ["an ETag on its 200"]),
      ...(tagged(item["get"]) ? [] : ["an ETag on the 200 of its GET"]),
    ];
    return faults.map((fault) => ({
      place: `${path} PATCH ${route}`,
      message: `a change by merge patch names ${fault}`,
    }));
  });
}

if (import.meta.main) {
  report(
    DESCRIPTIONS.flatMap((path) => [
      ...apiNameFindings(path, read(path)),
      ...timeNameFindings(path, read(path)),
      ...locationFindings(path, read(path)),
      ...parameterNameFindings(path, read(path)),
      ...conditionalChangeFindings(path, read(path)),
    ]),
  );
}
