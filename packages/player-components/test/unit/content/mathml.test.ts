import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { bodyRoot, placeItem, renderBody } from "../../placed-item.ts";

/** The namespace of MathML. */
const MATHML = "http://www.w3.org/1998/Math/MathML";

test("a MathML expression is rendered as MathML in the page, in the language it declares", async () => {
  const item = placeItem(
    itemMarkup(
      `<p><math xmlns="${MATHML}" display="block" xml:lang="en"><mfrac linethickness="2px"><mn>1</mn><mn>2</mn></mfrac></math></p>`,
    ),
  );
  await item.updateComplete;
  const math = bodyRoot(item).querySelector("math");
  expect(math?.namespaceURI).toBe(MATHML);
  expect(math?.getAttribute("display")).toBe("block");
  expect(math?.getAttribute("lang")).toBe("en");
  const fraction = math?.querySelector("mfrac");
  expect(fraction?.namespaceURI).toBe(MATHML);
  expect(fraction?.getAttribute("linethickness")).toBe("2px");
  expect(
    [...(fraction?.children ?? [])].map((number) => [
      number.namespaceURI,
      number.textContent,
    ]),
  ).toEqual([
    [MATHML, "1"],
    [MATHML, "2"],
  ]);
});

test("only the MathML Core attributes that present an expression are rendered", async () => {
  const item = placeItem(
    itemMarkup(
      `<p><math xmlns="${MATHML}" xmlns:xlink="http://www.w3.org/1999/xlink"><mi onclick="alert(1)" href="https://example.org/" xlink:href="https://example.org/" autofocus="" tabindex="0" style="color: red" data-note="x" mathvariant="bold">x</mi><mglyph src="javascript:alert(1)" alt="y"/></math></p>`,
    ),
  );
  await item.updateComplete;
  const identifier = bodyRoot(item).querySelector("mi");
  expect(
    [...(identifier?.attributes ?? [])].map((attribute) => attribute.name),
  ).toEqual(["mathvariant"]);
  expect(bodyRoot(item).querySelector("mglyph")?.attributes).toHaveLength(0);
});

/** player/rendering#Fences of an expression */
test("a fenced expression shows its fences and separators, which browsers no longer draw", async () => {
  const shown = async (fenced: string) => {
    const item = placeItem(
      itemMarkup(`<p><math xmlns="${MATHML}">${fenced}</math></p>`),
    );
    await item.updateComplete;
    const math = bodyRoot(item).querySelector("math");
    expect(math?.querySelector("mfenced")).toBeNull();
    return math?.textContent;
  };
  const [a, b, c] = ["<mi>a</mi>", "<mi>b</mi>", "<mi>c</mi>"] as const;
  expect(await shown(`<mfenced>${a}</mfenced>`)).toBe("(a)");
  expect(await shown(`<mfenced>${a}${b}${c}</mfenced>`)).toBe("(a,b,c)");
  expect(
    await shown(
      `<mfenced open="[" close=")" separators="; |">${a}${b}${c}${a}</mfenced>`,
    ),
  ).toBe("[a;b|c|a)");
  expect(
    await shown(`<mfenced open="|" close="|" separators="">${a}${b}</mfenced>`),
  ).toBe("|ab|");
  expect(await shown("<mfenced/>")).toBe("()");
});

/** player/rendering#Vector and set in letters of their own */
test("a letter and a digit of a mathvariant are those that Unicode has for it, also where the row around them states it", async () => {
  const shown = async (content: string) => {
    const { body } = await renderBody(
      itemMarkup(`<p><math xmlns="${MATHML}">${content}</math></p>`),
    );
    return body.querySelector("math")?.textContent ?? "";
  };
  expect(
    await shown(
      '<mi>v</mi><mi>R</mi><mi mathvariant="bold">v</mi><mi mathvariant="double-struck">R</mi>',
    ),
  ).toBe("vR𝐯ℝ");
  expect(
    await shown(
      '<mstyle mathvariant="bold"><mi>A</mi><mi>ω</mi><mn>10</mn><mi mathvariant="script">L</mi><mi mathvariant="normal">d</mi></mstyle><mi>x</mi>',
    ),
  ).toBe("𝐀𝛚𝟏𝟎ℒdx");
});

/**
 * player/rendering#Letters of every alphabet of mathematics
 *
 * Beside each `mathvariant`, the first and the last letter and digit of its
 * alphabet, from the charts of Unicode.
 */
test.each([
  ["bold", "𝐀𝐳𝚨𝛡𝟎𝟗"],
  ["italic", "𝐴𝑧𝛢𝜛"],
  ["bold-italic", "𝑨𝒛𝜜𝝕"],
  ["script", "𝒜𝓏"],
  ["bold-script", "𝓐𝔃"],
  ["fraktur", "𝔄𝔷"],
  ["double-struck", "𝔸𝕫𝟘𝟡"],
  ["bold-fraktur", "𝕬𝖟"],
  ["sans-serif", "𝖠𝗓𝟢𝟫"],
  ["bold-sans-serif", "𝗔𝘇𝝖𝞏𝟬𝟵"],
  ["sans-serif-italic", "𝘈𝘻"],
  ["sans-serif-bold-italic", "𝘼𝙯𝞐𝟉"],
  ["monospace", "𝙰𝚣𝟶𝟿"],
])(
  "the letters and digits of the mathvariant %s are those of its alphabet, %s at the ends",
  async (variant, ends) => {
    const kinds = [
      "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz",
      "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡϴΣΤΥΦΧΨΩ∇αβγδεζηθικλμνξοπρςστυφχψω∂ϵϑϰϕϱϖ",
      "0123456789",
    ];
    const { body } = await renderBody(
      itemMarkup(
        `<p><math xmlns="${MATHML}">${kinds.map((plain) => `<mi mathvariant="${variant}">${plain}</mi>`).join("")}</math></p>`,
      ),
    );
    const drawn = [...body.querySelectorAll("mi")]
      .map(({ textContent }) => textContent)
      .filter((letters) => !kinds.includes(letters));
    expect(
      drawn.flatMap((letters) => [
        Array.from(letters).at(0),
        Array.from(letters).at(-1),
      ]),
    ).toEqual(Array.from(ends));
    for (const letters of drawn) {
      const plain = kinds.find(
        (kind) => kind.normalize("NFKC") === letters.normalize("NFKC"),
      );
      expect(plain).toBeDefined();
      expect(
        Array.from(letters).filter((letter) => plain?.includes(letter)),
      ).toEqual([]);
    }
  },
);

/** player/rendering#Vector and operator outside an identifier */
test("a bold letter and a bold operator are drawn so in every element, and a bold word stays one that a screen reader reads", async () => {
  const bold = (name: string, text: string) =>
    `<${name} mathvariant="bold">${text}</${name}>`;
  const { body } = await renderBody(
    itemMarkup(
      `<p><math xmlns="${MATHML}">${bold("mtext", "v")}${bold("mo", "∇")}${bold("ms", "a")}<mstyle mathvariant="bold-italic"><mo>∂</mo></mstyle>${bold("mtext", "jika")}<mtext>v</mtext></math></p>`,
    ),
  );
  const tokens = [...body.querySelectorAll("mtext, mo, ms")];
  expect(tokens.map(({ textContent }) => textContent)).toEqual([
    "𝐯",
    "𝛁",
    "𝐚",
    "𝝏",
    "jika",
    "v",
  ]);
  expect(
    tokens.map((token) => Number(getComputedStyle(token).fontWeight) > 400),
  ).toEqual([false, false, false, false, true, false]);
});

test("a word in italics and one without serifs are set so, and a single letter stays the one that every browser slants, all as typed", async () => {
  const { body } = await renderBody(
    itemMarkup(
      `<p><math xmlns="${MATHML}"><mtext mathvariant="sans-serif-italic">jika</mtext><mi mathvariant="italic">x</mi><mtext mathvariant="bold-script">AB</mtext></math></p>`,
    ),
  );
  const [word, letter, name] = body.querySelectorAll("mtext, mi");
  expect([word, letter, name].map((token) => token?.textContent)).toEqual([
    "jika",
    "x",
    "𝓐𝓑",
  ]);
  expect(word && getComputedStyle(word)).toMatchObject({
    fontFamily: "sans-serif",
    fontStyle: "italic",
    fontWeight: "400",
  });
});

test("an element of mathematics named as every object's constructor takes nothing of the item with it", async () => {
  const item = placeItem(
    itemMarkup(
      `<p><math xmlns="${MATHML}"><constructor foo="x"><mi>a</mi></constructor></math></p>`,
    ),
  );
  await item.updateComplete;
  expect(bodyRoot(item).querySelector("math")?.textContent).toBe("a");
});
