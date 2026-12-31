import { focusedElement } from "@provatia/browser-testing/shadow-roots";
import { activate, MODALITIES } from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { accessibleNodes } from "../../accessibility-tree.ts";
import { placeInteraction, type Placement } from "../../placed-item.ts";

/** What the interactions of these tests differ in. */
interface Maxima {
  readonly cardinality?: "single" | "multiple";
  readonly maxAssociations: number;
  /** The `match-max` of each source, and of each target. */
  readonly source: number;
  readonly target: number;
  /** The words of a third answer, `OPEN`, if there is one. */
  readonly third?: string;
}

/** A match interaction of two statements, `S1` and `S2`, and their answers. */
function statements({
  cardinality = "multiple",
  maxAssociations,
  source,
  target,
  third,
}: Maxima): string {
  const choices = (texts: Readonly<Record<string, string>>, most: number) =>
    `<qti-simple-match-set>${Object.entries(texts)
      .map(
        ([identifier, text]) =>
          `<qti-simple-associable-choice identifier="${identifier}" match-max="${String(most)}">${text}</qti-simple-associable-choice>`,
      )
      .join("")}</qti-simple-match-set>`;
  return itemMarkup(
    `<qti-match-interaction response-identifier="RESPONSE" max-associations="${String(maxAssociations)}"><qti-prompt>Judge each statement.</qti-prompt>${choices({ S1: "Mars has two moons", S2: "Mars has rings" }, source)}${choices({ TRUE: "True", FALSE: "False", ...(third === undefined ? {} : { OPEN: third }) }, target)}</qti-match-interaction>`,
    `<qti-response-declaration identifier="RESPONSE" cardinality="${cardinality}" base-type="directedPair"/>`,
  );
}

/** Statements of which each takes one answer, and any the same. */
const TABLE = statements({ maxAssociations: 2, source: 1, target: 2 });

/** Statements that compete: an answer that one takes is gone for the other. */
const ONE_TO_ONE = statements({ maxAssociations: 2, source: 1, target: 1 });

/**
 * The interaction of `markup`, placed as `shown` asks: the control of a pair,
 * the pairs of the response reported last, and the message shown.
 */
async function placeRows(markup: string, shown?: Placement) {
  const placed = await placeInteraction(
    markup,
    "provatia-match-interaction",
    shown,
  );
  const { component, reported } = placed;
  const control = (pair: string) => {
    const found = component.shadowRoot?.querySelector<HTMLElement>(
      `[data-pair="${pair}"]`,
    );
    if (!found) {
      throw new Error(`the interaction shows no control of ${pair}`);
    }
    return found;
  };
  return {
    ...placed,
    control,
    pairs: () => {
      const response = reported.get("RESPONSE") as
        { list: { directedPair: string[][] } | null } | undefined;
      return response?.list?.directedPair.map((pair) => pair.join(" "));
    },
    message: () => component.querySelector('[slot="messages"]')?.textContent,
  };
}

/** player/rendering#Match */
test("a source that takes several matches is a group of buttons, and pressing one matches it or undoes the match", async () => {
  const { component, control, message, pairs } = await placeRows(
    statements({ maxAssociations: 2, source: 2, target: 2 }),
  );
  expect(
    component.shadowRoot?.querySelectorAll('.row[role="group"]'),
  ).toHaveLength(2);
  await userEvent.click(control("S1 TRUE"));
  await userEvent.click(control("S2 FALSE"));
  expect(pairs()).toEqual(["S1 TRUE", "S2 FALSE"]);
  await component.updateComplete;
  expect(control("S1 TRUE").getAttribute("aria-pressed")).toBe("true");
  expect(control("S1 FALSE").getAttribute("aria-disabled")).toBe("true");
  control("S1 FALSE").click();
  await component.updateComplete;
  expect(pairs()).toEqual(["S1 TRUE", "S2 FALSE"]);
  expect(message()).toBe("No more choices can be matched.");
  await userEvent.click(control("S1 TRUE"));
  expect(pairs()).toEqual(["S2 FALSE"]);
});

/** player/rendering#Match changed */
for (const modality of MODALITIES) {
  test(`a source that takes one match has it replaced by the next one pressed, also once no more can be made: ${modality}`, async () => {
    const { control, message, pairs } = await placeRows(TABLE);
    await activate(control("S1 TRUE"), modality);
    await activate(control("S2 TRUE"), modality);
    await activate(control("S1 FALSE"), modality);
    expect(pairs()).toEqual(["S2 TRUE", "S1 FALSE"]);
    expect(message()).toBe("");
  });
}

test("a source that takes one match is a group of radio buttons, one stop of Tab, whose answer the arrow keys change", async () => {
  const { component, control, pairs } = await placeRows(TABLE);
  const row = component.shadowRoot?.querySelector<HTMLElement>(".row");
  if (!row) {
    throw new Error("the interaction shows no row");
  }
  await expect.element(row).toHaveRole("radiogroup");
  await expect.element(row).toHaveAccessibleName("Mars has two moons");
  await userEvent.tab();
  expect(component.shadowRoot?.activeElement).toBe(control("S1 TRUE"));
  await userEvent.keyboard("{ArrowRight}");
  expect(component.shadowRoot?.activeElement).toBe(control("S1 FALSE"));
  expect(pairs()).toEqual(["S1 FALSE"]);
  await component.updateComplete;
  expect(
    ["S1 TRUE", "S1 FALSE"].map((pair) => control(pair).ariaChecked),
  ).toEqual(["false", "true"]);
  await userEvent.tab();
  expect(component.shadowRoot?.activeElement).toBe(control("S2 TRUE"));
  await userEvent.tab({ shift: true });
  expect(component.shadowRoot?.activeElement).toBe(control("S1 FALSE"));
});

test("a match pressed twice stays where no other source could need its place", async () => {
  const { control, pairs } = await placeRows(TABLE);
  await userEvent.dblClick(control("S1 TRUE"));
  expect(pairs()).toEqual(["S1 TRUE"]);
});

/** player/rendering#Match with a choice taken elsewhere */
test("a target that another source holds is refused by the name of that source, and free once it is pressed there again", async () => {
  const { component, control, message, pairs } = await placeRows(ONE_TO_ONE);
  await userEvent.click(control("S1 TRUE"));
  await component.updateComplete;
  expect(control("S2 TRUE").getAttribute("aria-disabled")).toBe("true");
  control("S2 TRUE").click();
  await component.updateComplete;
  expect(pairs()).toEqual(["S1 TRUE"]);
  expect(message()).toBe(
    "The choice “True” is already matched with “Mars has two moons”.",
  );
  await userEvent.click(control("S1 TRUE"));
  await userEvent.click(control("S2 TRUE"));
  await userEvent.click(control("S1 FALSE"));
  expect(pairs()).toEqual(["S2 TRUE", "S1 FALSE"]);
  await component.updateComplete;
  expect(message()).toBe("");
});

/** player/rendering#Arrow keys over a choice already used */
test("where the sources compete, the arrow keys move the focus alone, and the space bar matches and takes back", async () => {
  const { component, control, message, pairs } = await placeRows(ONE_TO_ONE);
  await userEvent.click(control("S1 TRUE"));
  control("S2 FALSE").focus();
  await userEvent.keyboard("{ArrowLeft}");
  expect(component.shadowRoot?.activeElement).toBe(control("S2 TRUE"));
  await userEvent.keyboard("{ArrowDown}");
  expect(component.shadowRoot?.activeElement).toBe(control("S2 FALSE"));
  await component.updateComplete;
  expect(pairs()).toEqual(["S1 TRUE"]);
  expect(message()).toBe("");
  await userEvent.keyboard(" ");
  expect(pairs()).toEqual(["S1 TRUE", "S2 FALSE"]);
  await userEvent.keyboard(" ");
  expect(pairs()).toEqual(["S1 TRUE"]);
});

test("bound to a single pair, the interaction has its one match replaced by the next", async () => {
  const { control, reported } = await placeRows(
    statements({
      cardinality: "single",
      maxAssociations: 0,
      source: 1,
      target: 1,
    }),
  );
  await userEvent.click(control("S1 TRUE"));
  await userEvent.click(control("S2 TRUE"));
  expect(reported.get("RESPONSE")).toEqual({
    base: { directedPair: ["S2", "TRUE"] },
  });
});

test.each([
  ["of several matches", 2, "aria-pressed"],
  ["of one match", 1, "aria-checked"],
])(
  "read-only, the controls of a source %s refuse the pointer, touch, and the keyboard without a word of who holds the target, and take the focus",
  async (_, source, state) => {
    const responses = {
      RESPONSE: { list: { directedPair: [["S1", "TRUE"]] } },
    };
    const { component, control, reported } = await placeRows(
      statements({ maxAssociations: 0, source, target: 1 }),
      { responses, readOnly: true },
    );
    for (const modality of MODALITIES) {
      for (const pair of ["S1 TRUE", "S2 TRUE"]) {
        await activate(control(pair), modality);
      }
    }
    expect(component.shadowRoot?.activeElement).toBe(control("S2 TRUE"));
    expect(
      ["S1 TRUE", "S2 TRUE"].map((pair) => control(pair).getAttribute(state)),
    ).toEqual(["true", "false"]);
    expect(
      ["S1 TRUE", "S2 TRUE"].map((pair) =>
        control(pair).getAttribute("aria-disabled"),
      ),
    ).toEqual(["true", "true"]);
    expect(component.querySelector('[slot="messages"] > span')).toBeNull();
    expect(component.response).toEqual(responses.RESPONSE);
    expect(reported).toEqual(new Map());
  },
);

/** player/accessibility#Arrow keys from right to left */
test("from right to left, the arrow keys to the sides move to the radio button on that side", async () => {
  // Of two, either arrow leads to the other.
  const { control } = await placeRows(
    statements({ maxAssociations: 2, source: 1, target: 2, third: "Open" })
      .replace("<qti-match-interaction", '<div dir="rtl">$&')
      .replace("</qti-match-interaction>", "$&</div>"),
  );
  const [first, second] = [control("S1 TRUE"), control("S1 FALSE")];
  expect(second.getBoundingClientRect().right).toBeLessThan(
    first.getBoundingClientRect().left,
  );
  first.focus();
  await userEvent.keyboard("{ArrowLeft}");
  expect(focusedElement()).toBe(second);
  await userEvent.keyboard("{ArrowRight}");
  expect(focusedElement()).toBe(first);
});

/** player/accessibility#Alternative text and labels from content */
test("a source whose author gives it a label is named by it, and another by its words", async () => {
  await placeRows(
    TABLE.replace(
      'identifier="S1"',
      'identifier="S1" aria-label="Mars, two moons"',
    ),
  );
  expect(
    (await accessibleNodes())
      .filter(({ role }) => role === "radiogroup")
      .map(({ name }) => name),
  ).toEqual(["Mars, two moons", "Mars has rings"]);
});
