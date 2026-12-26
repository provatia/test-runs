/**
 * How the component reads the messages of the frame, where the content's
 * code runs: their forms, and the bounds on what they carry.
 */
import { MAX_STATE_BYTES } from "@provatia/kernel-client";
import { expect, test } from "vitest";

import { frameMessage } from "../../src/interactions/portable-custom/messages.ts";

/** A response of the string `text`. */
function response(text: string) {
  return { base: { string: text } };
}

test("a state the kernel keeps is taken with its response", () => {
  const state = "é".repeat(MAX_STATE_BYTES / 2);
  expect(
    frameMessage({ type: "changed", response: response("Phobos"), state }),
  ).toEqual({ type: "changed", response: response("Phobos"), state });
});

test("a state longer than the kernel keeps is left out, and its response taken", () => {
  const state = `${"é".repeat(MAX_STATE_BYTES / 2)}a`;
  for (const type of ["changed", "done"] as const) {
    expect(frameMessage({ type, response: response("Phobos"), state })).toEqual(
      { type, response: response("Phobos"), state: undefined },
    );
  }
  expect(frameMessage({ type: "ready", state })).toEqual({
    type: "ready",
    state: undefined,
  });
  expect(
    frameMessage({
      type: "current",
      request: 3,
      response: response("Phobos"),
      state,
    }),
  ).toEqual({
    type: "current",
    request: 3,
    response: response("Phobos"),
    state: undefined,
  });
});

/** What is taken of a `type` message whose response cannot be read. */
function unreadable(type: "changed" | "done") {
  return { type, isUnreadable: true, response: undefined, state: undefined };
}

test("a response whose JSON is longer than 1 MiB, or that holds itself, is taken as one that cannot be read", () => {
  expect(
    frameMessage({
      type: "changed",
      response: response("a".repeat(1_048_576)),
    }),
  ).toEqual(unreadable("changed"));
  const record: { record: unknown[] } = { record: [] };
  record.record.push(record);
  expect(frameMessage({ type: "changed", response: record })).toEqual(
    unreadable("changed"),
  );
});

test("a response of each form of the JSON binding is taken", () => {
  for (const response of [
    { base: null },
    { list: [{ identifier: "ChoiceA" }] },
    { record: null },
  ]) {
    expect(frameMessage({ type: "changed", response })).toEqual({
      type: "changed",
      response,
      state: undefined,
    });
  }
});

test("a response or a state of another form, or one the frame could not read, is taken as one that cannot be read", () => {
  for (const response of [
    null,
    "Phobos",
    [{ base: null }],
    { string: "Phobos" },
    { base: null, list: null },
    {},
  ]) {
    expect(frameMessage({ type: "changed", response })).toEqual(
      unreadable("changed"),
    );
  }
  expect(
    frameMessage({ type: "done", response: response("Phobos"), state: 4 }),
  ).toEqual(unreadable("done"));
  expect(frameMessage({ type: "done", isUnreadable: true })).toEqual(
    unreadable("done"),
  );
});

test("an answer that names no question is not taken", () => {
  expect(
    frameMessage({ type: "validity", valid: true, message: "" }),
  ).toBeUndefined();
  expect(
    frameMessage({ type: "current", request: 1.5, response: undefined }),
  ).toBeUndefined();
});

test("a custom validity message is cut at 1,000 characters", () => {
  expect(
    frameMessage({
      type: "validity",
      request: 0,
      valid: false,
      message: "a".repeat(1001),
    }),
  ).toEqual({
    type: "validity",
    request: 0,
    valid: false,
    message: "a".repeat(1000),
  });
});

test("a height above 100,000 CSS pixels is taken as 100,000", () => {
  expect(frameMessage({ type: "size", height: 1e9 })).toEqual({
    type: "size",
    height: 100_000,
  });
  expect(frameMessage({ type: "size", height: Infinity })).toBeUndefined();
});

test("the modules that failed to load are taken up to 16, each cut at 1,000 characters", () => {
  const modules = Array.from({ length: 20 }, (_, index) =>
    `m${String(index)}`.padEnd(1001, "x"),
  );
  const message = frameMessage({ type: "unloaded", modules });
  expect(message).toEqual({
    type: "unloaded",
    modules: modules.slice(0, 16).map((module) => module.slice(0, 1000)),
  });
});
