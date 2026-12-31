import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import { expect, test } from "vitest";

import { readPnpDocument } from "../../../src/accessibility/pnp-document.ts";
import { spokenSettings } from "../../../src/accessibility/spoken-settings.ts";
import { textSettings } from "../../../src/accessibility/text-settings.ts";

/** The element of the one support `content` writes in a PNP document. */
function supportOf(content: string): Element {
  const support = new DOMParser().parseFromString(
    pnpDocument(content),
    "application/xml",
  ).documentElement.firstElementChild;
  if (support === null) {
    throw new Error("the content writes no support");
  }
  return support;
}

test("the interface languages are those of the document's language-of-interface supports, in its order", () => {
  expect(
    readPnpDocument(
      pnpDocument(
        '<language-of-interface xml:lang="jv"/><magnification/><language-of-interface xml:lang="id"/>',
      ),
    ).interfaceLanguages,
  ).toEqual(["jv", "id"]);
});

test("a document that prohibits language-of-interface asks for no interface language, whatever else names it", () => {
  expect(
    readPnpDocument(
      pnpDocument(
        '<language-of-interface xml:lang="id"/><activate-at-initialization-set><language-of-interface/></activate-at-initialization-set><prohibit-set><language-of-interface/></prohibit-set>',
      ),
    ).interfaceLanguages,
  ).toEqual([]);
});

test("an element of another namespace names no interface language", () => {
  expect(
    readPnpDocument(
      pnpDocument(
        '<language-of-interface xmlns="https://example.org/pnp" xml:lang="fr"/>',
      ),
    ).interfaceLanguages,
  ).toEqual([]);
});

test("an attempt without a PNP document has no interface language", () => {
  expect(readPnpDocument(undefined).interfaceLanguages).toEqual([]);
});

test("the settings of text appearance are read, and the height of a line is line-height, else line-spacing", () => {
  const appearance =
    "<text-appearance><font-size>18</font-size><font-face><font-name>Atkinson\n  Hyperlegible</font-name><font-name>Verdana</font-name><generic-font-face>sans serif</generic-font-face></font-face><line-spacing>2</line-spacing><line-height>1.5</line-height><letter-spacing>2</letter-spacing><uniform-font-sizing/><word-spacing>4</word-spacing></text-appearance>";
  expect(textSettings(supportOf(appearance))).toEqual({
    scale: 1.5,
    fontNames: ["Atkinson Hyperlegible", "Verdana"],
    genericFontFace: "sans serif",
    lineHeight: 1.5,
    letterSpacing: 2,
    wordSpacing: 4,
    uniformFontSizing: true,
  });
  expect(
    textSettings(
      supportOf(
        "<text-appearance><line-spacing>2</line-spacing></text-appearance>",
      ),
    ).lineHeight,
  ).toBe(2);
});

test("a font size below 6 is a multiple of the default, and one from 6 is in points", () => {
  const scale = (size: string) =>
    textSettings(
      supportOf(
        `<text-appearance><font-size>${size}</font-size></text-appearance>`,
      ),
    ).scale;
  expect(["1.6", "5.9", "6", "12", ""].map(scale)).toEqual([
    1.6, 5.9, 0.5, 1, 1,
  ]);
});

test("an empty rate of speech is read as the default", () => {
  expect(
    spokenSettings(supportOf("<spoken><speech-rate></speech-rate></spoken>"))
      .speechRate,
  ).toBe(180);
});

/** player/accessibility#Size at which nothing is seen */
test("a size, a line height, or a rate of speech that is not above 0 counts as not given", () => {
  expect(
    textSettings(
      supportOf(
        "<text-appearance><font-size>0</font-size><line-height>0</line-height><line-spacing>1.5</line-spacing></text-appearance>",
      ),
    ),
  ).toMatchObject({ scale: 1, lineHeight: 1.5 });
  expect(
    spokenSettings(supportOf("<spoken><speech-rate>0</speech-rate></spoken>"))
      .speechRate,
  ).toBe(180);
});

test("a volume below 0, which the XSD allows, is read as silence", () => {
  expect(
    spokenSettings(supportOf("<spoken><volume>-0.5</volume></spoken>")).volume,
  ).toBe(0);
});
