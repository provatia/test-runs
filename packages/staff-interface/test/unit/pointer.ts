/**
 * Takes the pointer to the corner of the page before the tests of a file. The
 * files of a run share the page, and a pointer left where something appears
 * is on that, as what was done stays while it is.
 */
import { beforeAll } from "vitest";
import { userEvent } from "vitest/browser";

beforeAll(async () => {
  await userEvent.hover(document.documentElement, {
    position: { x: 0, y: 0 },
    force: true,
  });
});
