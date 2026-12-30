import { expect, test } from "vitest";

import { pinFindings, unreadFiles } from "../check-pins.ts";

test.each([
  ["image: postgres:17", 1],
  [`image: postgres:17@sha256:${"a".repeat(64)}`, 0],
  ["  - uses: actions/checkout@v5", 1],
  [`  - uses: actions/checkout@${"a".repeat(40)}`, 0],
  ["  - uses: ./.github/actions/qti-schemas", 0],
  ["  - uses: docker://alpine:3", 1],
  ["container: node:26", 1],
  ["FROM scratch", 0],
  [`FROM rust@sha256:${"a".repeat(64)} AS build\nFROM build`, 0],
  ["FROM rust:1 AS build\nFROM build", 1],
])("%j has %i references that could change", (text, count) => {
  const found = pinFindings({ path: "a.yaml", text: `a:\n${text}` });
  expect(found.map(({ place }) => place)).toEqual(
    Array(count).fill("a.yaml:2"),
  );
});

test.each([
  ["b/compose.yaml", 0],
  ["b/compose.proxy.yaml", 0],
  ["b/proxy.yaml", 1],
  ["c/compose.yaml", 1],
  ["Dockerfile", 0],
  ["c/Dockerfile", 0],
  ["b/Dockerfile", 1],
  [".github/workflows/ci.yml", 1],
])("Dependabot misses the image of %s %i times", (path, count) => {
  const text = `image: a:1@sha256:${"0".repeat(64)}`;
  const settings =
    "ecosystem: docker\n    directories: [/, /c]\n" +
    "ecosystem: docker-compose\n    directories:\n      [\n        /a,\n        /b,\n      ]";
  expect(unreadFiles([{ path, text }], settings)).toHaveLength(count);
});
