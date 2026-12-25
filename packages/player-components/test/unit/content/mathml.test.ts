import { expect, test } from "vitest";

import { itemMarkup } from "../../../samples/items.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";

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

test("an element of mathematics named as every object's constructor takes nothing of the item with it", async () => {
  const item = placeItem(
    itemMarkup(
      `<p><math xmlns="${MATHML}"><constructor foo="x"><mi>a</mi></constructor></math></p>`,
    ),
  );
  await item.updateComplete;
  expect(bodyRoot(item).querySelector("math")?.textContent).toBe("a");
});
