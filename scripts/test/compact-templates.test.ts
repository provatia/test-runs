import { expect, test } from "vitest";

import { compactTemplates } from "../bundles/compact-templates.ts";

test("a template of styles or markup loses the layout of its source, whatever its expressions hold", () => {
  expect(
    compactTemplates(
      [
        "const RULES = css`",
        "  ${unsafeCSS([1, 2].map((n) => `.w-${n} {}`).join(`\n`))}",
        "  /* A comment. */",
        "  .é :first-child, .é:is(a, b) {",
        "    margin: ${ABOVE} ${BESIDE};",
        '    content: "; ";',
        "  }",
        "`;",
        "const LIST = html`<ul>",
        "  ${words.map((word) => html`<li>",
        "    ${word}  <b>!</b>",
        "  </li>`)}",
        "</ul>`;",
        "const NONE = css`.a {",
        "}`;",
        "const TEXT = raw`<ul>",
        "</ul>`;",
      ].join("\n"),
    ),
  ).toBe(
    [
      'const RULES = css` ${unsafeCSS([1, 2].map((n) => `.w-${n} {}`).join(`\n`))} .é :first-child,.é:is(a,b){margin:${ABOVE} ${BESIDE};content:"; ";}`;',
      "const LIST = html`<ul> ${words.map((word) => html`<li> ${word}  <b>!</b> </li>`)} </ul>`;",
      "const NONE = css`.a{}`;",
      "const TEXT = raw`<ul>",
      "</ul>`;",
    ].join("\n"),
  );
});
