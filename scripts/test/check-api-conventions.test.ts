import { expect, test } from "vitest";

import { conventionFindings } from "../check-api-conventions.ts";

/** What is found in a description, each as its place and its message. */
function found(description: Parameters<typeof conventionFindings>[0]) {
  return conventionFindings(description).map(
    ({ place, message }) => `${place}: ${message}`,
  );
}

/** services/api-conventions#Path named by a verb */
test.each([
  ["/v1/attempts/{attempt}/suspend", "suspend", "suspension"],
  ["/v1/staff-members/{staff_member}/deactivate", "deactivate", "deactivation"],
  ["/v1/items/{item}/adjudicate-next", "adjudicate", "adjudication"],
])("%s names an act by the verb %s", (route, verb, noun) => {
  expect(found({ paths: { [route]: {} } })).toEqual([
    `${route}: ${verb} is a verb; name the act ${noun}`,
  ]);
});

test.each([
  "/v1/attempts/{attempt}/suspension",
  "/v1/examinations/{examination}/close",
  "/v1/examinations/{examination}/release",
])("%s names an act by its noun", (route) => {
  expect(found({ paths: { [route]: {} } })).toEqual([]);
});

/** services/api-conventions#Member holding a time */
test("a member that holds a time ends in _at", () => {
  const time = { format: "date-time" };
  const properties = {
    closes_at: time,
    waiting_since: time,
    room: { properties: { reserved_until: time, reference: {} } },
  };
  const message = "a member holding a time is named <what happens>_at";
  expect(
    found({ paths: {}, components: { schemas: { A: { properties } } } }),
  ).toEqual([`waiting_since: ${message}`, `reserved_until: ${message}`]);
});

/** services/api-conventions#Creation at the singular of a collection */
test.each([
  [
    ["/v1/entry/attempt", "/v1/entry/attempts/{attempt}"],
    "/v1/entry/attempts/",
  ],
  [["/v1/delivery", "/v1/deliveries/{delivery}"], "/v1/deliveries/"],
])("a POST of %j creates at a singular", ([route = "", other = ""], plural) => {
  expect(found({ paths: { [route]: { post: {} }, [other]: {} } })).toEqual([
    `${route}: a creation is a POST to the collection, ${plural}`,
  ]);
});

test("a POST creates at a collection, or where no collection is", () => {
  const paths = {
    "/v1/entry": { post: {} },
    "/v1/examinations/{examination}/entries": { post: {} },
    "/v1/attempts": { post: {} },
    "/v1/attempts/{attempt}": {},
  };
  expect(found({ paths })).toEqual([]);
});

/** services/api-conventions#Parameter of two kinds */
test("a path parameter's name holds values of one schema", () => {
  const read = (name: string, type: string) => ({
    get: { parameters: [{ name, in: "path", schema: { type } }] },
  });
  const item = { "/v1/items/{item}": read("item", "integer") };
  const ofAttempt = "/v1/attempts/{attempt}/items";
  expect(
    found({
      paths: {
        ...item,
        [`${ofAttempt}/{item_key}`]: read("item_key", "string"),
      },
    }),
  ).toEqual([]);
  expect(
    found({
      paths: { ...item, [`${ofAttempt}/{item}`]: read("item", "string") },
    }),
  ).toEqual(["{item}: a path parameter's name holds one kind of value"]);
});

/** A reference to the schema `name`. */
function schemaOf(name: string) {
  return { $ref: `#/components/schemas/${name}` };
}

/** services/api-conventions#Location of what a request created */
test("a 201 names in Location what a GET reads", () => {
  const paths = (headers: object) => ({
    "/v1/groups": { post: { responses: { "201": { headers } } } },
    "/v1/groups/{group}": { get: {} },
    "/v1/sign-in": { post: { responses: { "201": {} } } },
    "/v1/invitations": { post: { responses: { "201": {} } } },
    "/v1/invitations/{invitation}": { delete: {} },
  });
  expect(found({ paths: paths({ Location: {} }) })).toEqual([]);
  expect(found({ paths: paths({}) })).toEqual([
    "/v1/groups: the 201 of a creation names what it created in Location",
  ]);
});

/** services/api-conventions#Location of what a request created */
test("a 201 names in Location what a GET of another path reads within what holds it", () => {
  const schema = (name: string) => ({
    content: { "application/json": { schema: schemaOf(name) } },
  });
  const description = (headers: object) => ({
    paths: {
      "/v1/responses/{response}/corrections": {
        post: { responses: { "201": { headers, ...schema("Correction") } } },
      },
      "/v1/responses/{response}/marks": {
        get: { responses: { "200": schema("Marks") } },
        post: { responses: { "201": schema("Mark") } },
      },
      "/v1/previews": {
        post: { responses: { "201": schema("Preview") } },
      },
    },
    components: {
      schemas: {
        Marks: { properties: { marks: { items: schemaOf("Mark") } } },
        Mark: { properties: { corrected: schemaOf("Correction") } },
        Correction: {},
        Preview: {},
      },
    },
  });
  expect(found(description({ Location: {} }))).toEqual([]);
  expect(found(description({}))).toEqual([
    "/v1/responses/{response}/corrections: the 201 of a creation names what it created in Location",
  ]);
});

/** services/api-conventions#Change without a tag */
test.each([
  [true, ["412", "428"], { ETag: {} }, []],
  [false, ["412", "428"], { ETag: {} }, ["a required If-Match"]],
  [true, ["412"], { ETag: {} }, ["428"]],
  [
    true,
    ["412", "428"],
    {},
    ["an ETag on its 200", "an ETag on the 200 of its GET"],
  ],
])(
  "a PATCH whose If-Match is required %s, answering %j, with the headers %j lacks %j",
  (required, statuses, headers, lacking) => {
    const tagged = { "200": { headers } };
    const paths = {
      "/v1/me": {
        get: { responses: tagged },
        patch: {
          parameters: [{ name: "If-Match", in: "header", required }],
          responses: {
            ...tagged,
            ...Object.fromEntries(statuses.map((status) => [status, {}])),
          },
        },
      },
    };
    expect(found({ paths })).toEqual(
      lacking.map(
        (name) => `PATCH /v1/me: a change by merge patch names ${name}`,
      ),
    );
  },
);
