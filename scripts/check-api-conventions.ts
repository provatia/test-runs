/**
 * Fails when the kernel's or the assessment platform's API description
 * breaks a naming rule of `specs/services/api-conventions`: a path that names
 * an act by a verb whose noun is another word, such as `suspend` for
 * `suspension`, or that creates a resource at the singular of its
 * collection ("Names in paths"); a path parameter whose name holds two
 * kinds of value ("Names of path parameters"); a member holding a time
 * whose name does not end in `_at` ("Names of times"); a `201` without the
 * `Location` of what it created, which a `GET` reads ("Location of a
 * creation"); a `PATCH` without a required `If-Match`, its `412` and
 * `428`, and an `ETag` on its `200` and on that of the `GET` of its path
 * ("Changes made on what was read"); or a `PATCH` whose body requires a
 * member, or holds an object that does, or any request that takes `null` for
 * a member without saying what it does ("Changes by merge patch").
 */
import { type Finding, read, report } from "./lib/workspace.ts";

/** A schema, as far as the rules read it. */
interface Schema {
  readonly $ref?: string;
  readonly type?: string | readonly string[];
  readonly format?: string;
  readonly required?: readonly string[];
  readonly properties?: Readonly<Record<string, Schema>>;
  readonly items?: Schema;
  readonly oneOf?: readonly Schema[];
}

/** An operation of a description, as far as the rules read it. */
interface Operation {
  readonly parameters?: readonly {
    readonly name: string;
    readonly in: string;
    readonly required?: boolean;
    readonly schema?: unknown;
  }[];
  readonly requestBody?: {
    readonly content: Readonly<Record<string, { readonly schema: Schema }>>;
  };
  readonly responses?: Readonly<
    Record<string, { readonly headers?: object; readonly content?: object }>
  >;
}

/** An API description, as far as the rules read it. */
interface Description {
  readonly paths: Readonly<Record<string, Readonly<Record<string, Operation>>>>;
  readonly components?: {
    readonly schemas?: Readonly<Record<string, Schema>>;
  };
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

/** The names of the schemas that `value` refers to itself. */
function namedIn(value: unknown): readonly string[] {
  return [
    ...JSON.stringify(value ?? {}).matchAll(/#\/components\/schemas\/(\w+)/g),
  ].flatMap(([, name]) => name ?? []);
}

/** The names of the schemas that `value` holds, those within them too. */
function schemasOf(
  value: unknown,
  { components }: Description,
): ReadonlySet<string> {
  const held = new Set(namedIn(value));
  // A set gives what is added to it meanwhile too.
  for (const name of held) {
    for (const within of namedIn(components?.schemas?.[name])) held.add(within);
  }
  return held;
}

/**
 * The `POST`s whose `201` names no path at which a `GET` reads what it
 * created: a member of the collection, or what holds it, as the marks of a
 * response hold a correction. What a `GET` of the same path reads is named by
 * that path already.
 */
function creationsWithoutALocation(description: Description): Finding[] {
  const { paths } = description;
  const readings = Object.entries(paths).filter(
    ([, { get }]) => get !== undefined,
  );
  const readMembers = new Set(
    readings.map(([route]) => route.replace(/\/\{[^/}]+\}$/, "/{}")),
  );
  const read = schemasOf(
    readings.map(([, { get }]) => get?.responses?.["200"]?.content),
    description,
  );
  return Object.entries(paths)
    .filter(([route, { get, post }]) => {
      const created = post?.responses?.["201"];
      return (
        created !== undefined &&
        !answersWith(post, "201", "Location") &&
        (readMembers.has(`${route}/{}`) ||
          (get === undefined &&
            namedIn(created.content).some((name) => read.has(name))))
      );
    })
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

/** The schema that `schema` refers to, or itself. */
function referred(schema: Schema, { components }: Description): Schema {
  const name = schema.$ref?.split("/").at(-1);
  return name === undefined ? schema : (components?.schemas?.[name] ?? {});
}

/** The body of a request, with the place of its members. */
interface Body {
  readonly place: string;
  readonly body: Schema;
}

/** Each body of a request of `method`, or of any. */
function bodies({ paths }: Description, method?: string): readonly Body[] {
  return Object.entries(paths).flatMap(([route, operations]) =>
    Object.entries(operations)
      .filter(([name]) => method === undefined || name === method)
      .flatMap(([name, { requestBody }]) =>
        Object.values(requestBody?.content ?? {}).map(({ schema }) => ({
          place: `${name.toUpperCase()} ${route} `,
          body: schema,
        })),
      ),
  );
}

/**
 * What a merge patch requires, of its body or of an object within, in any of
 * the forms that the object may have: whoever changes one member of it would
 * have to state the others too, which RFC 7396 keeps as they are.
 */
function membersAPatchRequires(description: Description): Finding[] {
  const required = (schema: Schema, place: string): string[] => {
    const object = referred(schema, description);
    const members = Object.entries(object.properties ?? {});
    return [
      ...members
        .filter(([member]) => object.required?.includes(member))
        .map(([member]) => `${place}/${member}`),
      ...members.flatMap(([member, held]) =>
        required(held, `${place}/${member}`),
      ),
      ...(object.oneOf ?? []).flatMap((form) => required(form, place)),
    ];
  };
  const places = bodies(description, "patch").flatMap(({ place, body }) =>
    required(body, place),
  );
  return [...new Set(places)].map((place) => ({
    place,
    message: "a merge patch may leave out any member",
  }));
}

/**
 * The members of a request that are described as taking `null`, and not what
 * it does: one that may be left out is described so by mistake, where it
 * refuses `null`.
 */
function nullsUnexplained(description: Description): Finding[] {
  return bodies(description).flatMap(({ place, body }) =>
    Object.entries(referred(body, description).properties ?? {})
      .filter(([, member]) => {
        const written = JSON.stringify(member);
        return written.includes('"null"') && !written.includes("`null`");
      })
      .map(([member]) => ({
        place: `${place}/${member}`,
        message: "a member that takes null says what null does",
      })),
  );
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
    ...membersAPatchRequires(description),
    ...nullsUnexplained(description),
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
