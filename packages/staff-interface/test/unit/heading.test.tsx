import { expect, test } from "vitest";

import { headingAfter } from "../../src/heading.ts";
import { buttonOf, showScreen } from "../support.tsx";

test("the heading takes the focus of a control that is gone, and none from a field gone on to", () => {
  const { host, show } = showScreen(
    <main>
      <h1 tabIndex={-1}>Year 12</h1>
      <input />
      <button>Remove Ani</button>
    </main>,
  );
  const field = host.querySelector("input");
  buttonOf(host, "Remove Ani").focus();
  const whileTyping = headingAfter();
  const whileWaiting = headingAfter();
  field?.focus();
  whileTyping();
  expect(document.activeElement).toBe(field);
  field?.blur();
  whileWaiting();
  expect(document.activeElement).toBe(host.querySelector("h1"));
  show(null);
});
