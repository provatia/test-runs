/** What a text of a question says, and what names it. */
import { expect, test } from "vitest";

import {
  nameOf,
  saysAsTitle,
  wordsOf,
} from "../../../../../src/screens/item-bank/question/words.ts";

test("a text is named by its words and by what its pictures show, and titled by its words alone", () => {
  const text =
    '<p>Under <img src="sun.png" alt="the sun"/></p><ul><li>one <b>s</b>ea</li><li>two<br/>seas</li></ul><p><ruby>漢<rp>(</rp><rt>かん</rt><rp>)</rp></ruby>字 <math xmlns="http://www.w3.org/1998/Math/MathML"><msup><mi>x</mi><mn>2</mn></msup></math></p>';
  expect(nameOf(text)).toBe("Under the sun one sea two seas 漢字 x^2");
  expect(wordsOf(text)).toBe("Under one sea two seas 漢字 x^2");
  expect(saysAsTitle(text, "Under one sea")).toBe(true);
  expect(saysAsTitle(text, "Under the sun")).toBe(false);
});
