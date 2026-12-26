import { pressEnterAt } from "@provatia/browser-testing/keys";
import { activate, MODALITIES } from "@provatia/player-testing/modalities";
import { expect, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { ENGLISH } from "../../../src/locales/index.ts";
import { partOf, placeInteraction, type Placement } from "../../placed-item.ts";
import { resizeViewport } from "../../viewport.ts";

/** An associate interaction of planets and moons, of `maxAssociations`. */
function bodies(maxAssociations: number): string {
  return itemMarkup(
    `<qti-associate-interaction response-identifier="RESPONSE" max-associations="${String(maxAssociations)}"><qti-prompt>Pair each planet with a moon.</qti-prompt><qti-simple-associable-choice identifier="Mars" match-max="1" match-group="Phobos Deimos">Mars</qti-simple-associable-choice><qti-simple-associable-choice identifier="Phobos" match-max="1">Phobos</qti-simple-associable-choice><qti-simple-associable-choice identifier="Io" match-max="1">Io</qti-simple-associable-choice><qti-simple-associable-choice identifier="Jupiter" match-max="1">Jupiter</qti-simple-associable-choice></qti-associate-interaction>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="pair"/>',
  );
}

/**
 * The interaction of `markup`, placed as `shown` asks, and a way to find
 * its choices.
 */
async function placeChoices(markup: string, shown?: Placement) {
  const placed = await placeInteraction(
    markup,
    "provatia-associate-interaction",
    shown,
  );
  const choice = (identifier: string) => {
    const found = placed.component.shadowRoot?.querySelector<HTMLElement>(
      `[data-choice-identifier="${identifier}"]`,
    );
    if (!found) {
      throw new Error(`the interaction shows no choice ${identifier}`);
    }
    return found;
  };
  return { ...placed, choice };
}

/**
 * player/rendering#Associate
 * player/accessibility#Pair reached by a screen reader user
 */
test("pressing one choice and then another pairs them, and the pair is listed with a control that undoes it and is named by both choices, joined by a word", async () => {
  const { component, choice, reported } = await placeChoices(bodies(2));
  await userEvent.click(choice("Mars"));
  expect(choice("Mars").getAttribute("aria-pressed")).toBe("true");
  await userEvent.click(choice("Phobos"));
  expect(reported.get("RESPONSE")).toEqual({
    list: { pair: [["Mars", "Phobos"]] },
  });
  await component.updateComplete;
  expect(
    [...component.querySelectorAll('[slot^="pair-0-"]')].map(
      (side) => side.textContent,
    ),
  ).toEqual(["Mars", "Phobos"]);
  const remove =
    component.shadowRoot?.querySelector<HTMLElement>(".pairs button");
  if (!remove) {
    throw new Error("the pair has no control that undoes it");
  }
  await expect
    .element(remove)
    .toHaveAccessibleName(
      `${ENGLISH.strings.association.remove} Mars ${ENGLISH.strings.association.joint} Phobos`,
    );
  await userEvent.click(remove);
  expect(reported.get("RESPONSE")).toEqual({ list: null });
});

test("read-only, the choices and the control of a pair refuse the pointer, touch, and the keyboard, and keep the focus", async () => {
  const responses = { RESPONSE: { list: { pair: [["Mars", "Phobos"]] } } };
  const { component, choice, reported } = await placeChoices(bodies(0), {
    responses,
    readOnly: true,
  });
  const remove = partOf(component, ".pairs button", "control of a pair");
  for (const modality of MODALITIES) {
    for (const control of [choice("Io"), choice("Jupiter"), remove]) {
      await activate(control, modality);
    }
  }
  expect(component.shadowRoot?.activeElement).toBe(remove);
  expect(choice("Io").getAttribute("aria-pressed")).toBe("false");
  for (const control of [choice("Io"), choice("Jupiter"), remove]) {
    expect(control.getAttribute("aria-disabled")).toBe("true");
  }
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
});

test("a pair outside a match group is refused with the locale's message, the first choice staying pressed, and a choice at its match-max cannot be pressed", async () => {
  const { component, choice, reported } = await placeChoices(bodies(0));
  await userEvent.click(choice("Mars"));
  await userEvent.click(choice("Io"));
  await component.updateComplete;
  expect(reported.has("RESPONSE")).toBe(false);
  expect(choice("Mars").getAttribute("aria-pressed")).toBe("true");
  const message = component.querySelector('[slot="messages"] span');
  expect(message?.textContent).toBe(ENGLISH.strings.association.unpairable);
  expect(message?.getAttribute("lang")).toBe("en");
  await userEvent.click(choice("Phobos"));
  await component.updateComplete;
  expect(choice("Mars").getAttribute("aria-disabled")).toBe("true");
  expect(choice("Io").hasAttribute("aria-disabled")).toBe(false);
  choice("Mars").click();
  await component.updateComplete;
  expect(choice("Mars").getAttribute("aria-pressed")).toBe("false");
  expect(component.querySelector('[slot="messages"] span')?.textContent).toBe(
    "The choice “Mars” is already matched with “Phobos”.",
  );
});

test("once max-associations pairs are made, a choice pressed is refused with the message the interaction declares for the maximum", async () => {
  const { component, choice, reported } = await placeChoices(
    bodies(2)
      .replaceAll('match-max="1"', 'match-max="2"')
      .replace(
        "<qti-associate-interaction ",
        '<qti-associate-interaction data-max-selections-message="Make two pairs only" ',
      ),
  );
  for (const planet of ["Mars", "Jupiter"]) {
    await userEvent.click(choice(planet));
    await userEvent.click(choice("Phobos"));
  }
  await userEvent.click(choice("Io"), { force: true });
  await component.updateComplete;
  expect(choice("Io").getAttribute("aria-pressed")).toBe("false");
  expect(reported.get("RESPONSE")).toEqual({
    list: {
      pair: [
        ["Mars", "Phobos"],
        ["Jupiter", "Phobos"],
      ],
    },
  });
  expect(component.querySelector('[slot="messages"]')?.textContent).toBe(
    "Make two pairs only",
  );
});

/** player/rendering#One pair replaced */
test("where the interaction takes one pair in all, the next replaces it once its second choice is pressed", async () => {
  const { choice, reported } = await placeChoices(bodies(1));
  await userEvent.click(choice("Mars"));
  await userEvent.click(choice("Phobos"));
  await userEvent.click(choice("Phobos"));
  expect(reported.get("RESPONSE")).toEqual({
    list: { pair: [["Mars", "Phobos"]] },
  });
  await userEvent.click(choice("Io"));
  expect(reported.get("RESPONSE")).toEqual({
    list: { pair: [["Phobos", "Io"]] },
  });
});

test("a pair made already is refused by the names of its choices", async () => {
  const { component, choice, reported } = await placeChoices(
    bodies(0).replaceAll('match-max="1"', 'match-max="2"'),
  );
  for (const [first, second] of [
    ["Io", "Jupiter"],
    ["Jupiter", "Io"],
  ] as const) {
    await userEvent.click(choice(first));
    await userEvent.click(choice(second));
  }
  await component.updateComplete;
  expect(reported.get("RESPONSE")).toEqual({
    list: { pair: [["Io", "Jupiter"]] },
  });
  expect(component.querySelector('[slot="messages"]')?.textContent).toBe(
    "The choice “Io” is already matched with “Jupiter”.",
  );
});

test("undoing a pair moves the focus to the control that takes its place, and the control is marked with the locale's language", async () => {
  const { choice, component } = await placeChoices(bodies(2));
  await userEvent.click(choice("Mars"));
  await userEvent.click(choice("Phobos"));
  await userEvent.click(choice("Io"));
  await userEvent.click(choice("Jupiter"));
  await component.updateComplete;
  const remove = (index: number) =>
    partOf(
      component,
      `#remove-${String(index)}`,
      `control of pair ${String(index)}`,
    );
  expect(remove(1).lang).toBe("en");
  await userEvent.click(remove(1));
  await component.updateComplete;
  expect(component.shadowRoot?.activeElement).toBe(remove(0));
  await userEvent.click(remove(0));
  await component.updateComplete;
  expect(component.shadowRoot?.activeElement).toBe(choice("Mars"));
});

/** player/design-system#Word wider than the screen */
test("with its text at twice its size on a screen 320 pixels wide, a pair breaks a word that is wider", async () => {
  await resizeViewport(320, 640);
  const root = document.documentElement;
  root.style.fontSize = "200%";
  onTestFinished(() => {
    root.style.fontSize = "";
  });
  const responses = { RESPONSE: { list: { pair: [["Mars", "Phobos"]] } } };
  await placeChoices(
    bodies(2).replace(">Mars<", ">mempertanggungjawabkannya<"),
    { responses },
  );
  expect(root.scrollWidth).toBe(root.clientWidth);
});

/**
 * Clicks `element` as a tap at `x`, `y` does on iOS, where WebKit counts each
 * as a first one.
 */
function tapOnce(
  element: HTMLElement,
  { x, y }: DOMRect = element.getBoundingClientRect(),
): void {
  element.dispatchEvent(
    new PointerEvent("click", {
      bubbles: true,
      cancelable: true,
      composed: true,
      clientX: x,
      clientY: y,
      detail: 1,
      pointerType: "touch",
    }),
  );
}

/** player/accessibility#Pair undone by a double click */
test.each([
  ["a double click", (control: HTMLElement) => userEvent.dblClick(control)],
  [
    "two taps",
    async (control: HTMLElement) => {
      const place = control.getBoundingClientRect();
      tapOnce(control, place);
      await new Promise(requestAnimationFrame);
      tapOnce(control, place);
    },
  ],
])(
  "%s on the control of a pair undoes that pair, and not the one that takes its place",
  async (_, pressTwice) => {
    const pairs = [
      ["Mars", "Phobos"],
      ["Io", "Jupiter"],
    ];
    const responses = { RESPONSE: { list: { pair: pairs } } };
    const { component, reported } = await placeChoices(bodies(2), {
      responses,
    });
    await pressTwice(partOf(component, "#remove-0", "control of the pair"));
    await component.updateComplete;
    expect(reported.get("RESPONSE")).toEqual({ list: { pair: [pairs[1]] } });
  },
);

/** player/accessibility#Two taps at two places */
test("a tap elsewhere right after one that undid a pair is taken", async () => {
  const responses = { RESPONSE: { list: { pair: [["Mars", "Phobos"]] } } };
  const { component } = await placeChoices(bodies(2), { responses });
  tapOnce(partOf(component, "#remove-0", "control of the pair"));
  await component.updateComplete;
  const choice = partOf(component, "[data-choice-identifier]", "first choice");
  tapOnce(choice);
  await component.updateComplete;
  expect(choice.getAttribute("aria-pressed")).toBe("true");
});

/** player/accessibility#Pair undone by a key pressed twice */
test("Enter pressed twice on the control of a pair undoes that pair, and not the one that takes its place", async () => {
  const pairs = [
    ["Mars", "Phobos"],
    ["Io", "Jupiter"],
  ];
  const responses = { RESPONSE: { list: { pair: pairs } } };
  const { component, reported } = await placeChoices(bodies(2), { responses });
  const remove = () => partOf(component, "#remove-0", "control of the pair");
  const start = performance.now();
  remove().focus();
  pressEnterAt(start);
  await component.updateComplete;
  expect(component.shadowRoot?.activeElement).toBe(remove());
  pressEnterAt(start);
  await component.updateComplete;
  expect(reported.get("RESPONSE")).toEqual({ list: { pair: [pairs[1]] } });
});
