/**
 * The font of formulas while it loads, in a file of its own: Vitest gives each
 * file a page, where no other test has loaded it.
 */
import { nextEvent } from "@provatia/browser-testing/events";
import { findThroughShadowRoots } from "@provatia/browser-testing/shadow-roots";
import { expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ResponseChangedEvent } from "../../../src/index.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { bodyRoot, placeItem } from "../../placed-item.ts";

/** player/rendering#Formula on a slow network */
test("while the font loads, the question is read and answered, and each formula's place says that it loads", async () => {
  const { promise: arrival, resolve: arrive } =
    Promise.withResolvers<undefined>();
  vi.stubGlobal(
    "FontFace",
    class extends FontFace {
      override async load(): Promise<FontFace> {
        await arrival;
        return super.load();
      }
    },
  );
  onTestFinished(() => {
    vi.unstubAllGlobals();
  });
  const formula =
    '<math xmlns="http://www.w3.org/1998/Math/MathML"><msqrt><mn>2</mn></msqrt></math>';
  const item = placeItem(
    itemMarkup(
      `<p>What is ${formula} squared?</p><qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-simple-choice identifier="two">2</qti-simple-choice><qti-simple-choice identifier="root">${formula}</qti-simple-choice></qti-choice-interaction>`,
    ),
  );
  const loading = ENGLISH.strings.item.formulaLoading;
  await expect
    .poll(() => bodyRoot(item).querySelector("p")?.textContent)
    .toBe(`What is ${loading} squared?`);
  const awaited = bodyRoot(item).querySelector(".provatia-awaited");
  if (awaited === null) {
    throw new Error("nothing holds the place of the formula");
  }
  // Hidden for a moment, so that it does not flash on a fast network.
  expect(getComputedStyle(awaited).animationDuration).toBe("0.22s");
  await expect
    .poll(() => awaited.checkVisibility({ visibilityProperty: true }))
    .toBe(true);

  await expect.poll(() => findThroughShadowRoots(item, "input")).toBeDefined();
  const answered = nextEvent(item, ResponseChangedEvent.type);
  await userEvent.click(findThroughShadowRoots(item, "input") as Element);
  await answered;
  expect(bodyRoot(item).querySelector("math")).toBeNull();

  arrive(undefined);
  await item.updateComplete;
  expect(bodyRoot(item).querySelector("p math")?.textContent).toBe("2");
  expect(findThroughShadowRoots(item, ".provatia-awaited")).toBeUndefined();
});
