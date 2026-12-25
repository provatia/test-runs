/**
 * Fails when the kernel's or the assessment platform's API description
 * breaks a naming rule of `specs/services/api-conventions`: a path that names
 * an act by a verb whose noun is another word, such as `suspend` for
 * `suspension`, or that creates a resource at the singular of its
 * collection ("Names in paths"); a path parameter whose name holds two
 * kinds of value ("Names of path parameters"); a member holding a time
 * whose name does not end in `_at` ("Names of times"); a `201` of a `POST`
 * to a collection without the `Location` of what it created ("Location of a
 * creation"); or a `PATCH` without a required `If-Match`, its `412` and
 * `428`, and an `ETag` on its `200` and on that of the `GET` of its path
 * ("Changes made on what was read").
 */
import { type Finding, read, report } from "./lib/workspace.ts";

/** An operation of a description, as far as the rules read it. */
interface Operation {
  readonly parameters?: readonly {
    readonly name: string;
    readonly in: string;
    readonly required?: boolean;
    readonly schema?: unknown;
  }[];
  readonly responses?: Readonly<Record<string, { readonly headers?: object }>>;
}

/** An API description, as far as the rules read it. */
interface Description {
  readonly paths: Readonly<Record<string, Readonly<Record<string, Operation>>>>;
  readonly components?: object;
}

/** The verbs whose noun names an act of either API, and is another word. */
const NOUNS = new Map([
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

function verbsInPaths({ paths }: Description): Finding[] {
  return Object.keys(paths).flatMap((route) =>
    route
      .split(/[/-]/)
      .filter((word) => NOUNS.has(word))
      .map((word) => ({
        place: route,
        message: `${word} is a verb; name the act ${String(NOUNS.get(word))}`,
      })),
  );
}

function creationsAtASingular({ paths }: Description): Finding[] {
  return Object.entries(paths)
    .filter(([, operations]) => operations["post"] !== undefined)
    .map(([route]) => ({ route, plural: route.replace(/y$/, "ie") + "s/" }))
    .filter(({ plural }) =>
      Object.keys(paths).some((other) => other.startsWith(plural)),
    )
    .map(({ route, plural }) => ({
      place: route,
      message: `a creation is a POST to the collection, ${plural}`,
    }));
}

/** The path parameters whose name holds values of two schemas. */
function parametersOfTwoKinds({ paths }: Description): Finding[] {
  const schemas = Map.groupBy(
    Object.values(paths)
      .flatMap((operations) => Object.values(operations))
      .flatMap(({ parameters = [] }) => parameters)
      .filter((parameter) => parameter.in === "path"),
    ({ name }) => name,
  );
  return [...schemas]
    .filter(
      ([, held]) =>
        new Set(held.map(({ schema }) => JSON.stringify(schema))).size > 1,
    )
    .map(([name]) => ({
      place: `{${name}}`,
      message: "a path parameter's name holds one kind of value",
    }));
}

/** The members within `value` that hold a time and do not end in `_at`. */
function timesWithoutAt(value: unknown): Finding[] {
  if (typeof value !== "object" || value === null) return [];
  const { properties = {} } = value as {
    readonly properties?: Readonly<Record<string, { format?: string }>>;
  };
  return [
    ...Object.entries(properties)
      .filter(
        ([name, { format }]) => format === "date-time" && !name.endsWith("_at"),
      )
      .map(([name]) => ({
        place: name,
        message: "a member holding a time is named <what happens>_at",
      })),
    ...Object.values(value).flatMap(timesWithoutAt),
  ];
}

/** Whether the answer `status` of `operation` names the header `name`. */
function answersWith(
  operation: Operation | undefined,
  status: string,
  name: string,
): boolean {
  return Object.hasOwn(operation?.responses?.[status]?.headers ?? {}, name);
}

/** The `POST`s to a collection whose members a `GET` reads. */
function creationsWithoutALocation({ paths }: Description): Finding[] {
  const readMembers = new Set(
    Object.entries(paths)
      .filter(([, operations]) => operations["get"] !== undefined)
      .map(([route]) => route.replace(/\/\{[^/}]+\}$/, "/{}")),
  );
  return Object.entries(paths)
    .filter(
      ([route, { post }]) =>
        readMembers.has(`${route}/{}`) &&
        post?.responses?.["201"] !== undefined &&
        !answersWith(post, "201", "Location"),
    )
    .map(([route]) => ({
      place: route,
      message: "the 201 of a creation names what it created in Location",
    }));
}

function changesOnWhatWasNotRead({ paths }: Description): Finding[] {
  return Object.entries(paths).flatMap(([route, { get, patch }]) => {
    if (patch === undefined) return [];
    const conditional = patch.parameters?.some(
      (parameter) =>
        parameter.in === "header" &&
        parameter.name === "If-Match" &&
        parameter.required === true,
    );
    return [
      ...(conditional ? [] : ["a required If-Match"]),
      ...["412", "428"].filter((status) => !patch.responses?.[status]),
      ...(answersWith(patch, "200", "ETag") ? [] : ["an ETag on its 200"]),
      ...(answersWith(get, "200", "ETag")
        ? []
        : ["an ETag on the 200 of its GET"]),
    ].map((lacking) => ({
      place: `PATCH ${route}`,
      message: `a change by merge patch names ${lacking}`,
    }));
  });
}

/** What breaks a rule in `description`. */
export function conventionFindings(description: Description): Finding[] {
  return [
    ...verbsInPaths(description),
    ...creationsAtASingular(description),
    ...parametersOfTwoKinds(description),
    ...timesWithoutAt(description),
    ...creationsWithoutALocation(description),
    ...changesOnWhatWasNotRead(description),
  ];
}

if (import.meta.main) {
  report(
    ["docs/kernel-api/openapi.json", "docs/platform-api/openapi.json"].flatMap(
      (path) =>
        conventionFindings(JSON.parse(read(path)) as Description).map(
          ({ place, message }) => ({ place: `${path} ${place}`, message }),
        ),
    ),
  );
}
