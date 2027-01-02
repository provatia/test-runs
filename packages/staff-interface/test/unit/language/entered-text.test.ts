import { expect, test } from "vitest";

import { asSeen, plain } from "../../../src/language/entered-text.ts";

test("a name is read as a reader sees it, in one spelling", () => {
  for (const [written, seen] of [
    ["Year 12", "Year 12"],
    ["\u{202A}Year\u{A0}12\u{202C}\u{200B} ", "Year 12"],
    ["Year \u{200B}\u{2009} 12", "Year 12"],
    ["Ye\u{AD}ar\u{2060} 1\u{FEFF}2", "Year 12"],
    ["Year\u{200D} 12", "Year 12"],
    ["Rene\u{200B}\u{301}e", "Ren\u{E9}e"],
    ["\u{200B}\u{200D} ", ""],
    // As wide as the letters beside it.
    ["山田\u{3000}花子", "山田\u{3000}花子"],
    // Persian parts a word with the one joiner, and Sinhala and Bengali
    // join letters with the other.
    [
      "\u{645}\u{6CC}\u{200C}\u{631}\u{648}\u{645}",
      "\u{645}\u{6CC}\u{200C}\u{631}\u{648}\u{645}",
    ],
    [
      "\u{DC1}\u{DCA}\u{200D}\u{DBB}\u{DD3}",
      "\u{DC1}\u{DCA}\u{200D}\u{DBB}\u{DD3}",
    ],
    [
      "\u{9B0}\u{200D}\u{9CD}\u{9AF}\u{9BE}",
      "\u{9B0}\u{200D}\u{9CD}\u{9AF}\u{9BE}",
    ],
    // Its place is that of the letters before it, right to left.
    ["\u{5D0} C++\u{200E} \u{5D1}", "\u{5D0} C++\u{200E} \u{5D1}"],
  ] as const) {
    expect(asSeen(written)).toBe(seen);
    expect(asSeen(seen)).toBe(seen);
  }
});

test("a number holds nothing that is not seen", () => {
  for (const written of [
    "80 02",
    " 80\u{A0}02\u{200B}",
    "8\u{200B}0 0\u{AD}2",
    "8\u{200D}0\u{200E} \u{202A}02\u{202C}",
    "80\u{3000}0\u{FE0E}2",
  ]) {
    expect(plain(written)).toBe("80 02");
  }
});
