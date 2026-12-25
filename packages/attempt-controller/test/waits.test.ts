import { MAX_WAIT_MILLISECONDS } from "@provatia/kernel-testing/waits";
import { expect, test } from "vitest";

test("a test outlasts its waits, so that one that fails says what it waited for", ({
  task,
}) => {
  expect(task.timeout).toBeGreaterThan(MAX_WAIT_MILLISECONDS);
});
