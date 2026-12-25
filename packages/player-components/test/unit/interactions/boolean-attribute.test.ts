import { expect, test } from "vitest";

import { booleanAttribute } from "../../../src/interactions/boolean-attribute.ts";

/** An element whose attribute `loop` is `value`, or that has none. */
function looping(value: string | undefined): Element {
  const element = document.createElement("qti-media-interaction");
  if (value !== undefined) {
    element.setAttribute("loop", value);
  }
  return element;
}

test("an xs:boolean attribute is true for the literals true and 1, with whitespace around them", () => {
  for (const value of ["true", "1", " true\n", "\t1 "]) {
    expect(booleanAttribute(looping(value), "loop"), value).toBe(true);
  }
});

test("an xs:boolean attribute is false for false, 0, any other value, and when absent", () => {
  for (const value of ["false", "0", "TRUE", "yes", "", undefined]) {
    expect(booleanAttribute(looping(value), "loop"), String(value)).toBe(false);
  }
});
