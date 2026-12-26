import { expect, test } from "vitest";

import { secretFindings } from "../check-secret-types.ts";

test.each([
  ["#[derive(Debug, Clone)]", "pub id_token: Option<String>", ["a.rs:7"]],
  ["#[derive(Clone)]", "pub id_token: Option<String>", []],
  ["#[derive(Debug)]", "password: Password", []],
  ["#[derive(Debug)]", "secret_digest: Vec<u8>", []],
])("a type with %s that holds %s is found at %j", (derive, field, places) => {
  const text = `use a;\n\n\n${derive}\npub struct Answer {\n    /// What it holds.\n    ${field},\n}\n`;
  expect(
    secretFindings({ path: "a.rs", text }).map(({ place }) => place),
  ).toEqual(places);
});

test.each([
  ["#[derive(Debug)]", "pub struct Password(String);", ["a.rs:2"]],
  ["#[derive(Clone)]", "pub struct Password(String);", []],
  ["#[derive(Debug)]", "struct IdempotencyKey(Option<String>);", []],
])("a type with %s that is %s is found at %j", (derive, type, places) => {
  const text = `${derive}\n${type}\n`;
  expect(
    secretFindings({ path: "a.rs", text }).map(({ place }) => place),
  ).toEqual(places);
});
