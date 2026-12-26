import { expect, test } from "vitest";

import { SCREEN_PATHS, screenAt } from "../../../src/navigation/paths.ts";

test("a path that names a screen is not taken for a parameter", () => {
  expect(screenAt("/item-bank/import")).toEqual({
    screen: "/item-bank/import",
    parameters: {},
  });
  expect(screenAt("/item-bank/itm_1")).toEqual({
    screen: "/item-bank/:content",
    parameters: { content: "itm_1" },
  });
});

test("each parameter of a path is given by its name, decoded", () => {
  expect(screenAt("/examinations/exm_1/marking/Q%2F1/rsp_1")).toEqual({
    screen: "/examinations/:examination/marking/:item/:taken",
    parameters: { examination: "exm_1", item: "Q/1", taken: "rsp_1" },
  });
});

/** platform/staff-interface/navigation#Room named with a slash */
test("what a person named may hold any character", () => {
  expect(
    screenAt(`/examinations/exm_1/rooms/${encodeURIComponent("Lab 2/3?")}`),
  ).toEqual({
    screen: "/examinations/:examination/rooms/:room",
    parameters: { examination: "exm_1", room: "Lab 2/3?" },
  });
});

test.for(["../users/me", "..\\users", "%2E%2E", "..", "itm_1?a=b", "itm_1#a"])(
  "%s is no identifier, and its address that of no screen",
  (given) => {
    const segment = encodeURIComponent(given).replaceAll(".", "%2E");
    expect(screenAt(`/item-bank/${segment}`)).toBeUndefined();
    expect(screenAt(`/item-bank/${segment}/versions/1`)).toBeUndefined();
  },
);

test("a slash at the end of a path names the same screen", () => {
  expect(screenAt("/examinations/")?.screen).toBe("/examinations");
});

test("a path of no screen, and one whose parameter encodes nothing, have none", () => {
  expect(screenAt("/elsewhere")).toBeUndefined();
  expect(screenAt("/examinations/exm_1/settings/more")).toBeUndefined();
  expect(screenAt("/examinations/exm_1/marking/100%/rsp_1")).toBeUndefined();
});

/** The files of the interface as they are written, by their path. */
const SOURCES = import.meta.glob<string>("../../../src/**/*.{ts,tsx}", {
  query: "?raw",
  import: "default",
  eager: true,
});

test("each path that the interface writes out leads to a screen", () => {
  const written = /["`]((?:\/(?:[\w-]+|\$\{[^{}"`?]*\}))+)/g;
  const areas = new Set(SCREEN_PATHS.map((path) => path.split("/")[1]));
  const paths = Object.entries(SOURCES).flatMap(([file, source]) =>
    [...source.matchAll(written)]
      .map(([, path = ""]) => ({ file, path }))
      .filter(({ path }) => areas.has(path.split("/")[1])),
  );
  expect(paths.length).toBeGreaterThan(200);
  expect(
    paths.filter(
      ({ path }) =>
        screenAt(path.replaceAll(/\$\{[^}]*\}/g, "x")) === undefined,
    ),
  ).toEqual([]);
});
