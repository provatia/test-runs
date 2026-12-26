import { expect, test } from "@playwright/test";

import { showStory, STORIES } from "./stories.ts";

/** The font family the host's theme gives the body text. */
const HOST_FONT_FAMILY = "host-sans";

/**
 * The elements of content whose font size the default style sheet of the
 * HTML standard's rendering section, or for ruby text that of CSS Ruby
 * Annotation Layout Module Level 1, appendix A.1, or for a formula MathML
 * Core, sets relative to the text around them, so that it follows the host's
 * size by that ratio.
 */
const RELATIVE_SIZES = "h1, h2, h3, h4, h5, h6, small, sub, sup, rt, math *";

/**
 * The samples that "Display" offers the candidate, each in the colours or the
 * size it is of.
 */
const SAMPLES = "[data-colors], [data-size]";

/** The font of formulas, which no brand's font can stand in for. */
const FORMULA_FONT_FAMILY = '"Provatia Formulas", math';

/**
 * player/design-system#Rebranding through semantic design tokens
 *
 * The host overrides every semantic colour, font family, and font size
 * token with values of its own, on the root and on every element that
 * names a variant, and no component token. Every colour, font family, and
 * font size each story then paints is one of the host's, but for the font of
 * a formula and the samples of "Display".
 */
for (const { id } of STORIES) {
  test(`${id} takes every colour and font from the semantic tokens`, async ({
    page,
  }) => {
    // Without motion, the components take the host's colours at once,
    // rather than through a transition.
    await page.emulateMedia({ reducedMotion: "reduce" });
    await showStory(page, id, "light");
    const foreign = await page.evaluate(
      ({ fontFamily, formulaFontFamily, relativeSizes, samples }) => {
        const root = [...document.styleSheets]
          .flatMap((sheet) => [...sheet.cssRules])
          .find(
            (rule): rule is CSSStyleRule =>
              rule instanceof CSSStyleRule && rule.selectorText === ":root",
          );
        const names = [...(root?.style ?? [])];
        const colors = names.filter((name) =>
          name.startsWith("--provatia-semantic-color-"),
        );
        const sizes = names.filter((name) =>
          name.startsWith("--provatia-semantic-font-size-"),
        );
        const families = names.filter((name) =>
          name.startsWith("--provatia-semantic-font-family-"),
        );
        const theme = new Map<string, string>([
          ...colors.map((name, index) => [name, `rgb(1, ${index + 1}, 255)`]),
          ...sizes.map((name, index) => [name, `${index + 17}px`]),
          ...families.map((name) => [name, fontFamily]),
        ] as [string, string][]);
        const style = document.createElement("style");
        style.textContent = `:root, [data-provatia-variant] { ${[...theme]
          .map(([name, value]) => `${name}: ${value};`)
          .join(" ")} }`;
        document.head.append(style);
        const hostColors = new Set(
          colors.map((name) => theme.get(name)).concat("rgba(0, 0, 0, 0)"),
        );
        const hostSizes = new Set(sizes.map((name) => theme.get(name)));

        const found: string[] = [];
        const check = (
          element: Element,
          property: string,
          allowed: Set<string | undefined>,
        ) => {
          const value = getComputedStyle(element).getPropertyValue(property);
          if (!allowed.has(value)) {
            found.push(`${element.localName} ${property}: ${value}`);
          }
        };
        const visit = (scope: ParentNode) => {
          for (const element of scope.querySelectorAll("*")) {
            const computed = getComputedStyle(element);
            // What no slot shows has no value of any property, and paints
            // nothing.
            if (element.matches(samples) || computed.display === "") {
              continue;
            }
            // A field paints its value, which no text node holds.
            const hasText =
              element.matches(
                'input:not([type="checkbox"], [type="radio"], [type="range"]), select, textarea',
              ) ||
              [...element.childNodes].some(
                (child) =>
                  child instanceof Text && child.textContent.trim() !== "",
              );
            if (hasText) {
              check(element, "color", hostColors);
              if (!element.matches(relativeSizes)) {
                check(element, "font-size", hostSizes);
              }
              check(
                element,
                "font-family",
                new Set([
                  element.matches("math *") ? formulaFontFamily : fontFamily,
                ]),
              );
            }
            check(element, "background-color", hostColors);
            for (const side of ["top", "right", "bottom", "left"]) {
              if (
                computed.getPropertyValue(`border-${side}-style`) !== "none" &&
                computed.getPropertyValue(`border-${side}-width`) !== "0px"
              ) {
                check(element, `border-${side}-color`, hostColors);
              }
            }
            if (computed.outlineStyle !== "none") {
              check(element, "outline-color", hostColors);
            }
            // The controls CSS Basic User Interface Module Level 4 gives
            // an accent colour.
            if (element.matches('input[type="range"], progress')) {
              check(element, "accent-color", hostColors);
            }
            if (element.shadowRoot !== null) {
              visit(element.shadowRoot);
            }
          }
        };
        const story = document.querySelector("#storybook-root");
        if (story !== null) {
          visit(story);
        }
        return found;
      },
      {
        fontFamily: HOST_FONT_FAMILY,
        formulaFontFamily: FORMULA_FONT_FAMILY,
        relativeSizes: RELATIVE_SIZES,
        samples: SAMPLES,
      },
    );
    expect(foreign).toEqual([]);
  });
}
