import { expect, test } from "vitest";

import { compactTemplates } from "../bundles/compact-templates.ts";

test("a template loses the layout of its source, whatever its expressions hold", () => {
  expect(
    compactTemplates(
      [
        "const RULES = css`",
        "  ${unsafeCSS([1, 2].map((n) => `.w-${n} {}`).join(`\n`))}",
        "  /* A comment. */",
        "  .é {",
        "    float: left;",
        "  }",
        "`;",
        "const LIST = html`<ul>",
        "  ${words.map((word) => html`<li>",
        "    ${word}  <b>!</b>",
        "  </li>`)}",
        "</ul>`;",
      ].join("\n"),
    ),
  ).toBe(
    [
      "const RULES = css` ${unsafeCSS([1, 2].map((n) => `.w-${n} {}`).join(`\n`))} .é { float: left; } `;",
      "const LIST = html`<ul> ${words.map((word) => html`<li> ${word}  <b>!</b> </li>`)} </ul>`;",
    ].join("\n"),
  );
});
