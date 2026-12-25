import { expect, test } from "vitest";

import {
  type Description,
  type Exchange,
  promises,
} from "../report-api-coverage.ts";

/** One operation, which makes a room of seats. */
const DESCRIPTION: Description = {
  paths: {
    "/v1/rooms/{room}": {
      post: {
        parameters: [
          { name: "room", in: "path" },
          { name: "Idempotency-Key", in: "header" },
        ],
        requestBody: {
          content: {
            "application/json": {
              schema: { properties: { name: {}, note: {} } },
            },
          },
        },
        responses: {
          "201": {
            description: "The room",
            headers: { Location: {} },
            content: {
              "application/json": {
                schema: { $ref: "#/components/schemas/Room" },
              },
            },
          },
          "409": {
            description: "`room_exists`: it exists. `name` is not a code",
          },
        },
      },
    },
  },
  components: {
    schemas: {
      Code: { enum: ["room_exists"] },
      Room: {
        properties: {
          seats: { items: { properties: { row: {} } } },
          next: { $ref: "#/components/schemas/Room" },
          labels: { additionalProperties: { properties: { text: {} } } },
        },
      },
    },
  },
};

const MADE: Exchange = {
  test: "a_room_is_made",
  operation: "POST /v1/rooms/{room}",
  status: "201",
  code: null,
  parameters: [],
  fields: ["idempotency-key"],
  sent: ["/name"],
  headers: ["location"],
  answered: ["/seats", "/seats/*", "/seats/*/row", "/labels/door/text"],
};
const REFUSED: Exchange = {
  ...MADE,
  test: "a_room_is_made_once",
  status: "409",
  code: "room_exists",
  sent: ["/name", "/note"],
  headers: [],
  answered: ["/code"],
};

/** What no test of `exchanges` asks for. */
function missing(...exchanges: Exchange[]): string[] {
  return promises(DESCRIPTION, exchanges)
    .filter(({ tests }) => tests.length === 0)
    .map(({ what }) => what);
}

test("each promise is missing while no test asks for it", () => {
  expect(missing()).toEqual([
    "takes header Idempotency-Key",
    "takes /name",
    "takes /note",
    "201",
    "201 with Location",
    "201 /seats",
    "201 /seats/*/row",
    "201 /next",
    "201 /labels",
    "201 /labels/*/text",
    "409",
    "409 room_exists",
  ]);
});

test("a member of a refused request is not one the operation takes", () => {
  expect(missing(MADE, REFUSED)).toEqual([
    "takes /note",
    "201 /next",
    "201 /labels",
  ]);
});

test("an exchange of another operation or code asks for nothing here", () => {
  expect(missing({ ...REFUSED, code: "other" })).toContain("409 room_exists");
  expect(missing({ ...MADE, operation: "GET /v1/rooms/{room}" })).toContain(
    "201",
  );
});

test("a promise names each test that asks once", () => {
  const [made] = promises(DESCRIPTION, [MADE, MADE, REFUSED]).filter(
    ({ what }) => what === "201",
  );
  expect(made?.tests).toEqual(["a_room_is_made"]);
});
