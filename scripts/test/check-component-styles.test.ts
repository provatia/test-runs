import { expect, test } from "vitest";

import { partFindings, styleFindings } from "../check-component-styles.ts";

/** player/design-system#Controls of one look */
test.each([
  ["<button", false],
  ['<button class="own"', false],
  ['<button class="provatia-button"', true],
  ['<button\n @click=${() => {}}\n class="provatia-button own"', true],
  ['<select class="provatia-field-control"', false],
  [
    '<span class="provatia-select"><select class="provatia-field-control"',
    true,
  ],
  ['<input type="range"', true],
])("whether a control that is written %s wears a part: %s", (tag, wears) => {
  const file = { path: "packages/player/src/a.ts", text: `${tag}>` };
  expect(partFindings(file)).toHaveLength(wears ? 0 : 1);
});

const TOKENS = new Set(["--provatia-semantic-color-text"]);

/** A stylesheet and a module, each with `declaration` on its third line. */
function styled(declaration: string) {
  return [
    { path: "a.css", text: `.a {\n\n${declaration}; }` },
    {
      path: "a.ts",
      text: `const A = css\`\n\`, B = css\`:host {\n${declaration}; }\`;`,
    },
  ];
}

/** player/design-system#Component styles */
test.each([
  "color: var(--provatia-semantic-color-text)",
  "stroke: currentColor",
  "margin: 0 auto",
  "inline-size: calc(100% - 0)",
  "grid-template-columns: repeat(3, 1fr)",
  "line-height: 0",
  "outline: none",
])("a component may hold the style %s", (declaration) => {
  for (const file of styled(declaration)) {
    expect(styleFindings(file, TOKENS)).toEqual([]);
  }
});

/** player/design-system#Component styles */
test.each([
  "color: #fff",
  "color: white",
  "background: linear-gradient(currentColor, white)",
  "color: rgb(0 0 0)",
  "margin: 4px",
  "margin: calc(1rem + 0)",
  "transition: color 200ms",
  "font-size: 90%",
  "line-height: 1.5",
  "color: var(--provatia-semantic-color-none)",
  "color: var(--provatia-semantic-color-text, 0)",
  "--provatia-semantic-color-text: inherit",
  "outline: auto",
])("a component does not hold the style %s", (declaration) => {
  for (const file of styled(declaration)) {
    expect(styleFindings(file, TOKENS)).toMatchObject([
      { place: `${file.path}:3` },
    ]);
  }
});

/** player/design-system#Component styles */
test("the frame of a portable custom interaction alone is as high as the viewport", () => {
  const styles = (path: string) =>
    styleFindings(
      { path, text: "const A = css`iframe { height: 100vh; }`;" },
      TOKENS,
    );
  expect(styles("src/portable-custom-interaction.ts")).toEqual([]);
  expect(styles("src/a.ts")).toHaveLength(1);
});

test.each([
  '<p style="color: red">',
  "element.style.color = x",
  "unsafeCSS(x)",
])("a style outside a stylesheet is found, as in %s", (text) => {
  expect(styleFindings({ path: "a.ts", text }, TOKENS)).toHaveLength(1);
});
