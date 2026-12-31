import { chromiumProtocol } from "@provatia/browser-testing/chromium-protocol";
import {
  activate,
  drag,
  MODALITIES,
} from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { accessibleNodes } from "../../accessibility-tree.ts";
import {
  handleOf,
  partOf,
  placeInteraction,
  type Placement,
} from "../../placed-item.ts";

/** The texts of the elements that name `gap`, in their order. */
function labelsOf(gap: HTMLElement): (string | null)[] | undefined {
  return gap.ariaLabelledByElements?.map(({ textContent }) => textContent);
}

/** A gap match interaction of the moons of Mars. */
const MOONS = itemMarkup(
  '<qti-gap-match-interaction response-identifier="RESPONSE" max-associations="2"><qti-prompt>Complete the sentence.</qti-prompt><qti-gap-text identifier="G1" match-max="1">Deimos</qti-gap-text><qti-gap-text identifier="G2" match-max="1">Phobos</qti-gap-text><p>The larger moon is <qti-gap identifier="GAP1"/>, the smaller <qti-gap identifier="GAP2"/>.</p></qti-gap-match-interaction>',
  '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/>',
);

/**
 * The gap match of `markup`, by default `MOONS`, placed as `shown` asks,
 * and a way to find its choices and gaps.
 */
async function placeGaps(shown?: Placement, markup = MOONS) {
  const placed = await placeInteraction(
    markup,
    "provatia-gap-match-interaction",
    shown,
  );
  const part = (identifier: string) => {
    const found =
      placed.component.shadowRoot?.querySelector<HTMLElement>(
        `[data-choice-identifier="${identifier}"]`,
      ) ??
      placed.component.querySelector<HTMLElement>(
        `[data-choice-identifier="${identifier}"]`,
      );
    if (!found) {
      throw new Error(`the interaction shows no ${identifier}`);
    }
    return found;
  };
  return { ...placed, part };
}

/**
 * player/rendering#Gap match
 */
test("pressing a choice and then a gap places the choice in the gap, which shows it in the running text", async () => {
  const { component, part, reported } = await placeGaps();
  await userEvent.click(part("G1"));
  expect(part("G1").getAttribute("aria-pressed")).toBe("true");
  await userEvent.click(part("GAP2"));
  expect(reported.get("RESPONSE")).toEqual({
    list: { directedPair: [["G1", "GAP2"]] },
  });
  await component.updateComplete;
  expect(part("GAP2").textContent).toBe("Deimos");
  expect(part("GAP2").hasAttribute("data-filled")).toBe(true);
  expect(labelsOf(part("GAP2"))).toEqual(["Answer 2 of 2", "Deimos"]);
  expect(part("G1").getAttribute("aria-disabled")).toBe("true");
});

// Apart from any press: Firefox 159 crashes where the page and Playwright, as
// it looks for what to press, both read what the same element refers to.
test("an empty gap is a button, named by its place and as empty, in the locale's words", async () => {
  const { part } = await placeGaps();
  const gap = part("GAP2");
  expect(gap.getAttribute("role")).toBe("button");
  expect(labelsOf(gap)).toEqual(["Answer 2 of 2", "Empty gap"]);
  expect(
    gap.ariaLabelledByElements?.map((label) => label.getAttribute("lang")),
  ).toEqual(["en", "en"]);
});

test("read-only, a choice refuses a drag and a press, and a gap a press, by the pointer, touch, the keyboard, and tapping, and nothing is told", async () => {
  const responses = { RESPONSE: { list: { directedPair: [["G1", "GAP1"]] } } };
  const { component, part, reported } = await placeGaps({
    responses,
    readOnly: true,
  });
  for (const modality of MODALITIES) {
    if (modality === "pointer" || modality === "touch") {
      const choice = part("G2");
      await drag(
        modality === "touch" ? handleOf(choice) : choice,
        part("GAP2"),
        modality,
      );
    }
    for (const identifier of ["G2", "GAP2", "GAP1"]) {
      await activate(part(identifier), modality);
    }
  }
  expect(part("G2").getAttribute("aria-pressed")).toBe("false");
  for (const identifier of ["G1", "G2", "GAP1", "GAP2"]) {
    expect(part(identifier).getAttribute("aria-disabled")).toBe("true");
  }
  expect([part("GAP1").textContent, part("GAP2").textContent]).toEqual([
    "Deimos",
    "",
  ]);
  expect(partOf(component, ".told", "status").textContent.trim()).toBe("");
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
});

test("a choice placed in a gap whose match group leaves it out is refused with the locale's message", async () => {
  const { component, part, reported } = await placeGaps(
    undefined,
    MOONS.replace(
      '<qti-gap identifier="GAP2"/>',
      '<qti-gap identifier="GAP2" match-group="G2"/>',
    ),
  );
  await userEvent.click(part("G1"));
  await userEvent.click(part("GAP2"));
  await component.updateComplete;
  expect(reported.has("RESPONSE")).toBe(false);
  expect(part("GAP2").textContent).toBe("");
  expect(component.querySelector('[slot="messages"]')?.textContent).toBe(
    ENGLISH.strings.association.unpairable,
  );
  // It stays picked, for a gap that takes it.
  await userEvent.click(part("GAP1"));
  expect(reported.get("RESPONSE")).toEqual({
    list: { directedPair: [["G1", "GAP1"]] },
  });
});

/** The gap match of a third choice, with both of its gaps filled. */
const FILLED = {
  markup: MOONS.replace(
    "<p>",
    '<qti-gap-text identifier="G3" match-max="1">Io</qti-gap-text><p>',
  ),
  responses: {
    RESPONSE: {
      list: {
        directedPair: [
          ["G1", "GAP1"],
          ["G2", "GAP2"],
        ],
      },
    },
  },
};

/** player/rendering#Choice of a filled gap replaced */
for (const modality of MODALITIES) {
  test(`a gap has its choice replaced by another, also once every gap is filled: ${modality}`, async () => {
    const { part, reported } = await placeGaps(FILLED, FILLED.markup);
    if (modality === "pointer") {
      await drag(part("G3"), part("GAP1"), modality);
    } else if (modality === "touch") {
      await drag(handleOf(part("G3")), part("GAP1"), modality);
    } else {
      await activate(part("G3"), modality);
      await activate(part("GAP1"), modality);
    }
    expect(reported.get("RESPONSE")).toEqual({
      list: {
        directedPair: [
          ["G2", "GAP2"],
          ["G3", "GAP1"],
        ],
      },
    });
  });
}

test("pressing a filled gap with no choice picked empties it, and a screen reader hears what was taken out", async () => {
  const { component, part, reported } = await placeGaps(FILLED);
  part("GAP1").focus();
  await userEvent.keyboard("{Enter}");
  expect(reported.get("RESPONSE")).toEqual({
    list: { directedPair: [["G2", "GAP2"]] },
  });
  await component.updateComplete;
  expect(partOf(component, '[role="status"]', "status").textContent).toBe(
    "“Deimos” taken out.",
  );
});

/** player/accessibility#Gap filled with a choice */
test("a filled gap is named by its place and its choice, apart from the button of that choice", async () => {
  await placeGaps(FILLED, FILLED.markup);
  const names = (await accessibleNodes())
    .filter(({ role }) => role === "button")
    .map(({ name }) => name);
  expect(names).toEqual([
    "Deimos",
    "Phobos",
    "Io",
    "Answer 1 of 2 Deimos",
    "Answer 2 of 2 Phobos",
  ]);
});

/** player/accessibility#Choice taken out by another */
test("a choice that takes out another says so: of its gap, or, where one may be placed, of any gap", async () => {
  const held = {
    responses: { RESPONSE: { list: { directedPair: [["G1", "GAP1"]] } } },
  };
  const one = MOONS.replace('max-associations="2"', 'max-associations="1"');
  for (const [markup, gap] of [
    [MOONS, "GAP1"],
    [one, "GAP2"],
  ] as const) {
    const { component, part } = await placeGaps(held, markup);
    await userEvent.click(part("G2"));
    await userEvent.click(part(gap));
    await component.updateComplete;
    expect(partOf(component, '[role="status"]', "status").textContent).toBe(
      "“Deimos” taken out.",
    );
  }
});

test("a choice placed where it is already changes nothing", async () => {
  const { component, part, reported } = await placeGaps(
    undefined,
    MOONS.replace(
      'identifier="G1" match-max="1"',
      'identifier="G1" match-max="2"',
    ),
  );
  for (const identifier of ["G1", "GAP1", "G1", "GAP1"]) {
    await userEvent.click(part(identifier));
  }
  await component.updateComplete;
  expect(reported.get("RESPONSE")).toEqual({
    list: { directedPair: [["G1", "GAP1"]] },
  });
  expect(part("G1").getAttribute("aria-pressed")).toBe("false");
  expect(component.querySelector('[slot="messages"]')?.textContent).toBe("");
});

test("a class qti-choices-bottom places the choices below the passage, first in the reading order still", async () => {
  const placed = await placeInteraction(
    MOONS.replace(
      "<qti-gap-match-interaction ",
      '<qti-gap-match-interaction class="qti-choices-bottom" ',
    ),
    "provatia-gap-match-interaction",
  );
  const choices = partOf(placed.component, ".choices", "choices");
  const passage = partOf(placed.component, '[part="passage"]', "passage");
  expect(choices.getBoundingClientRect().top).toBeGreaterThan(
    passage.getBoundingClientRect().bottom,
  );
  expect(choices.compareDocumentPosition(passage)).toBe(
    Node.DOCUMENT_POSITION_FOLLOWING,
  );
});

test("the interaction is a group named by its prompt, and a gap image is named by its object label", async () => {
  await placeInteraction(
    itemMarkup(
      '<qti-gap-match-interaction response-identifier="RESPONSE"><qti-prompt>Complete the sentence.</qti-prompt><qti-gap-img identifier="I1" object-label="A red planet"><img src="/mars.svg" alt="" width="40" height="40"/></qti-gap-img><p>The red planet is <qti-gap identifier="GAP1"/>.</p></qti-gap-match-interaction>',
      '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/>',
    ),
    "provatia-gap-match-interaction",
  );
  const nodes = await accessibleNodes();
  expect(nodes).toContainEqual(
    expect.objectContaining({ role: "group", name: "Complete the sentence." }),
  );
  expect(nodes).toContainEqual(
    expect.objectContaining({ role: "button", name: "A red planet" }),
  );
});

test("a choice takes a touch as a drag from its handle alone, so that a touch elsewhere on it scrolls the page", async () => {
  const { part } = await placeGaps();
  const handle = part("G1").querySelector<HTMLElement>(".handle");
  expect(
    handle === null ? undefined : getComputedStyle(handle).touchAction,
  ).toBe("none");
  expect(getComputedStyle(part("G1")).touchAction).toBe("auto");
});

test("in forced colours a touch drags a choice that is picked by its handle, through the edge that marks it", async () => {
  await chromiumProtocol().send("Emulation.setEmulatedMedia", {
    features: [{ name: "forced-colors", value: "active" }],
  });
  try {
    const { part, reported } = await placeGaps();
    await userEvent.click(part("G1"));
    await drag(handleOf(part("G1")), part("GAP2"), "touch");
    expect(reported.get("RESPONSE")).toEqual({
      list: { directedPair: [["G1", "GAP2"]] },
    });
  } finally {
    await chromiumProtocol().send("Emulation.setEmulatedMedia", {
      features: [],
    });
  }
});

test("a choice that is used up says so, and a gap the content names is described by what it holds", async () => {
  const { component, part } = await placeGaps(
    {},
    MOONS.replace(
      '<qti-gap identifier="GAP1"/>',
      '<qti-gap identifier="GAP1" aria-label="The larger moon"/>',
    ),
  );
  await userEvent.click(part("G1"));
  await userEvent.click(part("GAP1"));
  await component.updateComplete;
  expect(part("GAP1").getAttribute("aria-label")).toBe("The larger moon");
  expect(
    part("GAP1").ariaDescribedByElements?.map(({ textContent }) => textContent),
  ).toEqual(["Deimos"]);
  part("G1").click();
  await component.updateComplete;
  expect(component.querySelector('[slot="messages"] span')?.textContent).toBe(
    ENGLISH.strings.gapMatch.usedUp,
  );
  await userEvent.click(part("GAP1"));
  await component.updateComplete;
  expect(part("GAP1").ariaDescribedByElements ?? []).toEqual([]);
});
