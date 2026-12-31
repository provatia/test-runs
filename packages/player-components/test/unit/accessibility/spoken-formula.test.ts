import { expect, test } from "vitest";

import {
  spokenIn,
  withNamedLetters,
} from "../../../src/accessibility/spoken-formula.ts";
import { textAlternativeOf } from "../../../src/interactions/text-alternative.ts";

/** `content`, of HTML or MathML, as read-aloud says it in `language`. */
function said(content: string, language: string): string {
  const markup = content.replace(
    "<math>",
    '<math xmlns="http://www.w3.org/1998/Math/MathML">',
  );
  const text = textAlternativeOf(
    new DOMParser().parseFromString(`<p>${markup}</p>`, "application/xml")
      .documentElement,
    spokenIn(language),
  );
  return withNamedLetters(text, language);
}

const HALF = "<mfrac><mn>1</mn><mn>2</mn></mfrac>";

test.each([
  ["10<sup>2</sup> m", "10 to the power of 2 m", "10 pangkat 2 m"],
  ["10<sup>−4</sup>", "10 to the power of −4", "10 pangkat −4"],
  ["5 cm<sup>2</sup>", "5 cm to the power of 2", "5 cm pangkat 2"],
  [
    "2<sup>n+1</sup>",
    "2 to the power of open bracket n+1 close bracket",
    "2 pangkat buka kurung n+1 tutup kurung",
  ],
  ["H<sub>2</sub>O", "H 2 O", "H 2 O"],
  ["Ca<sup>2+</sup>", "Ca 2+", "Ca 2+"],
  ["x<sub>1</sub>", "x sub 1", "x indeks 1"],
  [
    "a<sub>n+1</sub>",
    "a sub open bracket n+1 close bracket",
    "a indeks buka kurung n+1 tutup kurung",
  ],
  ["the 1<sup>st</sup>", "the 1st", "the 1st"],
  ["sisi<sup>2</sup>", "sisi to the power of 2", "sisi pangkat 2"],
  ["is red.<sup>3</sup>", "is red. 3", "is red. 3"],
  ["Hitung <sup>2</sup>log 8", "Hitung 2 log 8", "Hitung 2 log 8"],
  [`<math>${HALF}</math>`, "1 over 2", "1 per 2"],
  [`<math><mn>12</mn>${HALF}</math>`, "12 and 1 over 2", "12 1 per 2"],
  [
    `<math><mtable><mtr><mtd><mn>1</mn></mtd><mtd>${HALF}</mtd></mtr></mtable></math>`,
    "1 1 over 2",
    "1 1 per 2",
  ],
  [
    "<math><mfrac><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mn>2</mn></mfrac></math>",
    "open bracket a+b close bracket over 2",
    "buka kurung a+b tutup kurung per 2",
  ],
  [
    "<math><msqrt><mn>2</mn></msqrt></math>",
    "the square root of 2",
    "akar kuadrat dari 2",
  ],
  [
    "<math><mroot><mn>8</mn><mn>3</mn></mroot></math>",
    "the cube root of 8",
    "akar pangkat tiga dari 8",
  ],
  [
    "<math><mroot><mn>16</mn><mn>4</mn></mroot></math>",
    "the fourth root of 16",
    "akar pangkat empat dari 16",
  ],
  [
    "<math><msubsup><mi>x</mi><mn>1</mn><mn>2</mn></msubsup></math>",
    "x sub 1 to the power of 2",
    "x indeks 1 pangkat 2",
  ],
  ["<math><mi>f</mi><mo>(</mo><mi>x</mi><mo>)</mo></math>", "f x", "f x"],
  [
    "<math><msup><mrow><mi>f</mi><mo>(</mo><mi>x</mi><mo>)</mo></mrow><mn>2</mn></msup></math>",
    "open bracket f x close bracket to the power of 2",
    "buka kurung f x tutup kurung pangkat 2",
  ],
  [
    '<math><mfenced open="[" close=")"><mn>0</mn><mn>1</mn></mfenced></math>',
    "open square bracket 0,1 close bracket",
    "buka kurung siku 0,1 tutup kurung",
  ],
  [
    '<math><mfenced open="(" close="]"><mn>0</mn><mn>1</mn></mfenced></math>',
    "open bracket 0,1 close square bracket",
    "buka kurung 0,1 tutup kurung siku",
  ],
  [
    "<math><mo>|</mo><mi>x</mi><mo>|</mo></math>",
    "vertical bar x vertical bar",
    "garis vertikal x garis vertikal",
  ],
  [
    "<math><munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><mi>i</mi></math>",
    "∑ from i=1 to n i",
    "∑ dari i=1 sampai n i",
  ],
  [
    "<math><msubsup><mo>∫</mo><mn>0</mn><mi>∞</mi></msubsup><mi>x</mi></math>",
    "∫ from 0 to ∞x",
    "∫ dari 0 sampai ∞x",
  ],
  [
    "<math><mmultiscripts><mi>C</mi><mprescripts/><mn>6</mn><mn>14</mn></mmultiscripts></math>",
    "6 14 C",
    "6 14 C",
  ],
  ["<math><msup><mn>30</mn><mo>∘</mo></msup></math>", "30°", "30°"],
  ["<math><mi>f</mi><mo>∘</mo><mi>g</mi></math>", "f ∘ g", "f ∘ g"],
  [
    "<math><mi>𝐯</mi><mo>∈</mo><mi>ℝ</mi></math>",
    "bold v∈double struck R",
    "v tebal∈struck ganda R",
  ],
  [
    "<math><mn>2</mn><msup><mi>𝐯</mi><mn>2</mn></msup></math>",
    "2 bold v to the power of 2",
    "2 v tebal pangkat 2",
  ],
  [
    "𝐅𝟏, ℒ, 𝓛, 𝔤, 𝖌𝐯",
    "bold F1, script L, bold script L, fraktur g, bold fraktur g bold v",
    "F1 tebal, aksara L, aksara L tebal, fraktur g, fraktur g tebal v tebal",
  ],
  ["𝑥, 𝗑, and ℓ™", "x, x, and l™", "x, x, and l™"],
  ["and/or (a)", "and/or (a)", "and/or (a)"],
])("%s", (content, english, indonesian) => {
  expect.soft(said(content, "en-GB")).toBe(english);
  expect.soft(said(content, "id")).toBe(indonesian);
});

test("a language without words of its own is given the formula on one line", () => {
  expect(said(`10<sup>2</sup> or <math>${HALF}</math>`, "de")).toBe(
    "10² or 1/2",
  );
});
