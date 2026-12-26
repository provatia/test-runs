/** What a text of a question says, and what names it. */
import { expect, test } from "vitest";

import {
  markedPlacesOf,
  nameOf,
  saysAsTitle,
  wordsOf,
} from "../../../../../src/screens/item-bank/question/words.ts";

test("a text is named by its words and by what its pictures show, and titled by its words alone", () => {
  const text =
    '<p>Under <img src="sun.png" alt="the sun"/></p><ul><li>one <b>s</b>ea</li><li>two<br/>seas</li></ul><p><ruby>漢<rp>(</rp><rt>かん</rt><rp>)</rp></ruby>字 <math xmlns="http://www.w3.org/1998/Math/MathML"><msup><mi>x</mi><mn>2</mn></msup></math>, 10<sup>-4</sup>, <b>M</b><sup>lle</sup>, <math xmlns="http://www.w3.org/1998/Math/MathML"><mi mathvariant="bold">v</mi></math></p>';
  const formulas = "x², 10⁻⁴, Mlle, 𝐯";
  expect(nameOf(text)).toBe(`Under the sun one sea two seas 漢字 ${formulas}`);
  expect(wordsOf(text)).toBe(`Under one sea two seas 漢字 ${formulas}`);
  expect(saysAsTitle(text, "Under one sea")).toBe(true);
  expect(saysAsTitle(text, "Under the sun")).toBe(false);
});

test("a word that a text explains twice has one help, and each gap is one of its own", () => {
  const helped = '<span data-catalog-idref="help1">orbit</span>';
  expect(markedPlacesOf(`<p>${helped} and ${helped}</p>`, "help")).toEqual([
    { id: "help1", words: "orbit" },
  ]);
  const gaps = '<p><span id="g1"/> or <span id="g2"/></p>';
  expect(markedPlacesOf(gaps, "gap").map(({ id }) => id)).toEqual(["g1", "g2"]);
});
