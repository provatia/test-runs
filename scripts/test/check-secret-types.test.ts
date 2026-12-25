import { expect, test } from "vitest";

import { secretFindings } from "../check-secret-types.ts";

test.each([
  ["#[derive(Debug, Clone)]", "pub id_token: Option<String>", ["a.rs:4"]],
  ["#[derive(Clone)]", "pub id_token: Option<String>", []],
  ["#[derive(Debug)]", "password: Password", []],
  ["#[derive(Debug)]", "secret_digest: Vec<u8>", []],
])("a type with %s that holds %s is found at %j", (derive, field, places) => {
  const text = `${derive}\npub struct Answer {\n    /// What it holds.\n    ${field},\n}\n`;
  expect(
    secretFindings({ path: "a.rs", text }).map(({ place }) => place),
  ).toEqual(places);
});
