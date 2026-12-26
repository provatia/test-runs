// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";
import { focusedElement } from "@provatia/browser-testing/shadow-roots";
import { expect, onTestFinished, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { accessibleNodes } from "../../accessibility-tree.ts";
import {
  bodyRoot,
  partOf,
  placeInteraction,
  type Placement,
} from "../../placed-item.ts";
import { turnedOn } from "../../supports.ts";
import { resizeViewport } from "../../viewport.ts";

/** What the interactions of these tests differ in. */
interface Differences {
  readonly attributes?: string;
  /** The `match-max` of each statement. */
  readonly most?: number;
  /** The statements, `S1` and on. */
  readonly claims?: readonly string[];
  /** The answers, by their identifiers. */
  readonly answers?: Readonly<Record<string, string>>;
  readonly direction?: "ltr" | "rtl";
  /** What stands before the interaction and after it. */
  readonly around?: readonly [before: string, after: string];
}

/** Statements to judge, two by "True" or "False" unless told otherwise. */
function statements({
  attributes = 'class="qti-match-tabular"',
  most = 1,
  claims = ["Mars has two moons", "Mars has rings"],
  answers = { TRUE: "True", FALSE: "False" },
  direction = "ltr",
  around: [before, after] = ["", ""],
}: Differences = {}): string {
  const set = (choices: readonly (readonly [string, string])[], most: number) =>
    `<qti-simple-match-set>${choices
      .map(
        ([identifier, text]) =>
          `<qti-simple-associable-choice identifier="${identifier}" match-max="${String(most)}">${text}</qti-simple-associable-choice>`,
      )
      .join("")}</qti-simple-match-set>`;
  return itemMarkup(
    `<div dir="${direction}">${before}<qti-match-interaction ${attributes} response-identifier="RESPONSE" max-associations="0"><qti-prompt>Judge each statement.</qti-prompt>${set(
      claims.map((claim, index) => [`S${String(index + 1)}`, claim]),
      most,
    )}${set(Object.entries(answers), 0)}</qti-match-interaction>${after}</div>`,
    '<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="directedPair"/>',
  );
}

/** The place of `element` in the page. */
function placeOf(element: Element): DOMRect {
  return element.getBoundingClientRect();
}

/** The interaction of `markup`, placed in a viewport `width` pixels wide. */
async function placeTable(
  width: number,
  differences?: Differences,
  placement?: Placement,
) {
  await resizeViewport(width, 896);
  const placed = await placeInteraction(
    statements(differences),
    "provatia-match-interaction",
    placement,
  );
  const { component, reported } = placed;
  return {
    ...placed,
    control: (pair: string) =>
      partOf(component, `[data-pair="${pair}"]`, `control of ${pair}`),
    /** The places of `text`, a text of the content, that are seen. */
    seen: (text: string) =>
      [...component.children]
        .filter(
          ({ assignedSlot, textContent }) =>
            textContent === text &&
            assignedSlot !== null &&
            assignedSlot.closest(".told") === null,
        )
        .map(placeOf),
    pairs: () => {
      const response = reported.get("RESPONSE") as
        { list: { directedPair: string[][] } | null } | undefined;
      return response?.list?.directedPair.map((pair) => pair.join(" "));
    },
  };
}

/** player/rendering#Statements in a table */
test("a table has each heading once, above a radio button for each statement, which a press at the corner of its cell reaches", async () => {
  const { component, control, pairs, seen } = await placeTable(1280, {
    attributes: 'class="qti-match-tabular" data-first-column-header="Claim"',
  });
  const [claim] = seen("Claim");
  const [first] = seen("Mars has two moons");
  const [second] = seen("Mars has rings");
  expect(claim?.bottom).toBeLessThan(first?.top ?? 0);
  expect(first?.bottom).toBeLessThan(second?.top ?? 0);
  for (const [heading, answer] of [
    ["True", "TRUE"],
    ["False", "FALSE"],
  ] as const) {
    const places = seen(heading);
    expect(places).toHaveLength(1);
    expect(places[0]?.bottom).toBeLessThan(first?.top ?? 0);
    for (const statement of ["S1", "S2"]) {
      const { left, right } = placeOf(control(`${statement} ${answer}`));
      expect((left + right) / 2).toBeGreaterThan(places[0]?.left ?? Infinity);
      expect((left + right) / 2).toBeLessThan(places[0]?.right ?? 0);
    }
  }
  const cell = partOf(component, '.cell:has([data-pair="S2 FALSE"])', "cell");
  expect(placeOf(cell).width).toBeGreaterThan(
    placeOf(control("S2 FALSE")).width,
  );
  await userEvent.click(cell, { position: { x: 1, y: 1 } });
  expect(pairs()).toEqual(["S2 FALSE"]);
  await component.updateComplete;
  expect(control("S2 FALSE").ariaChecked).toBe("true");
  // The mark says what is chosen, with no frame around it.
  await userEvent.hover(document.body);
  for (const answer of ["TRUE", "FALSE"]) {
    const style = getComputedStyle(control(`S2 ${answer}`));
    await expect
      .poll(() => [style.backgroundColor, style.borderColor, style.boxShadow])
      .toEqual(["rgba(0, 0, 0, 0)", "rgba(0, 0, 0, 0)", "none"]);
  }
});

/** player/rendering#Statements without room for a table */
test.each([390, 320])(
  "on a phone %s pixels wide, each statement has its answers beneath it, and nothing scrolls sideways",
  async (width) => {
    const { component, item, seen } = await placeTable(width, {
      attributes:
        'class="qti-match-tabular" data-first-column-header="Pernyataan"',
      answers: { B: "Benar", S: "Salah" },
    });
    // The space that the player leaves at the edges of a page.
    item.style.marginInline = "var(--provatia-semantic-space-inset-region)";
    await expect.poll(() => seen("Benar")).toHaveLength(2);
    expect(seen("Pernyataan")).toEqual([]);
    const [first, second] = seen("Benar");
    expect(first?.top).toBeGreaterThan(
      seen("Mars has two moons")[0]?.bottom ?? 0,
    );
    expect(first?.bottom).toBeLessThan(seen("Mars has rings")[0]?.top ?? 0);
    expect(second?.top).toBeGreaterThan(seen("Mars has rings")[0]?.bottom ?? 0);
    expect(component.scrollWidth).toBeLessThanOrEqual(component.clientWidth);
  },
);

/** player/rendering#Statements in a box as wide as its content */
test.each(["ltr", "rtl"] as const)(
  "390 pixels wide, a table of four answers in a cell of an HTML table has no room, and is there once the screen has it: %s",
  async (direction) => {
    const { component, item, seen } = await placeTable(390, {
      answers: { A: "Seen", B: "Tried", C: "Deduced", D: "Supposed" },
      direction,
      around: ["<table><tr><td>", "</td></tr></table>"],
    });
    await expect.poll(() => seen("Seen")).toHaveLength(2);
    const body = placeOf(bodyRoot(item).host);
    const { left, right } = placeOf(component);
    expect(left).toBeGreaterThanOrEqual(body.left);
    expect(right).toBeLessThanOrEqual(body.right);
    await resizeViewport(844, 390);
    await expect.poll(() => seen("Seen")).toHaveLength(1);
  },
);

/** player/rendering#Table that loses its room */
test("as the text grows until the table has no room, the answer and the focus stay, and the table is back once the text shrinks", async () => {
  const { component, control, pairs, seen } = await placeTable(414);
  await expect.poll(() => seen("False")).toHaveLength(1);
  const pressed = control("S2 FALSE");
  await userEvent.click(pressed);
  const { style } = document.documentElement;
  onTestFinished(() => {
    style.fontSize = "";
  });
  style.fontSize = "200%";
  await expect.poll(() => seen("False")).toHaveLength(2);
  expect(component.scrollWidth).toBeLessThanOrEqual(component.clientWidth);
  expect(focusedElement()).toBe(pressed);
  expect(control("S2 FALSE")).toBe(pressed);
  expect(pressed.ariaChecked).toBe("true");
  expect(pairs()).toEqual(["S2 FALSE"]);
  style.fontSize = "";
  await expect.poll(() => seen("False")).toHaveLength(1);
  expect(focusedElement()).toBe(pressed);
});

/** player/rendering#Statements that take several answers */
test("a statement that takes several answers has a checkbox in each cell of its row", async () => {
  const { component, control, pairs } = await placeTable(1280, { most: 2 });
  for (const pair of ["S1 TRUE", "S1 FALSE"]) {
    await userEvent.click(control(pair));
    await component.updateComplete;
    await expect.element(control(pair)).toHaveRole("checkbox");
    await expect.element(control(pair)).toBeChecked();
  }
  expect(pairs()).toEqual(["S1 TRUE", "S1 FALSE"]);
});

/** player/rendering#Headings hidden by the content */
test("headings that the content hides are not seen, and name the cells still", async () => {
  const { seen } = await placeTable(1280, {
    attributes: 'class="qti-match-tabular qti-header-hidden"',
  });
  expect(seen("Mars has two moons")).toHaveLength(1);
  expect(seen("True")).toEqual([]);
  expect(
    (await accessibleNodes())
      .filter(({ role }) => role === "radio")
      .map(({ name }) => name),
  ).toEqual(["True", "False", "True", "False"]);
});

/**
 * player/rendering#Headings of a table longer than the screen
 * player/rendering#Headings too high to keep in sight
 * player/rendering#Headings on a low screen
 */
test.each([
  { headings: "stay in sight below what the host covers", isKept: true },
  { headings: "of three lines stay in sight", lines: 3, isKept: true },
  {
    headings: "of three lines of Arabic stay in sight",
    lines: 3,
    language: "ar",
    isKept: true,
  },
  {
    headings: "of three lines at 200 % stay in sight",
    lines: 3,
    magnification: '<text zoom-amount="2"/>',
    isKept: true,
  },
  {
    headings: "of a question at 200 % stay in sight",
    magnification: '<all-content zoom-amount="2"/>',
    isKept: true,
  },
  { headings: "of four lines go by with the rows", lines: 4, isKept: false },
  {
    headings: "go by with the rows on a low screen",
    height: 400,
    isKept: false,
  },
])(
  "as a table longer than the screen is scrolled, headings $headings, and hide no control that takes the focus",
  async ({
    lines = 1,
    language = "en",
    magnification = "",
    height = 896,
    isKept,
  }) => {
    const COVERED = 50;
    const { component, control } = await placeTable(
      1280,
      {
        attributes: `class="qti-match-tabular" lang="${language}"`,
        claims: Array.from({ length: 30 }, (_, moon) => `Moon ${String(moon)}`),
        answers: {
          TRUE: Array.from({ length: lines }, () => "True").join("<br/>"),
          FALSE: "False",
        },
      },
      {
        supports: turnedOn(
          ["magnification"],
          `<magnification>${magnification}</magnification>`,
        ),
      },
    );
    await resizeViewport(1280, height);
    component.style.setProperty(
      "--provatia-component-item-covered-top",
      `${String(COVERED)}px`,
    );
    const root = document.documentElement;
    onTestFinished(() => {
      root.style.scrollPaddingTop = "";
      window.scrollTo(0, 0);
    });
    root.style.scrollPaddingTop = `${String(COVERED)}px`;
    const headings = partOf(component, ".heading", "heading");
    control("S20 TRUE").focus();
    control("S30 TRUE").scrollIntoView({ block: "end" });
    await expect
      .poll(() => Math.round(placeOf(headings).top) === COVERED)
      .toBe(isKept);
    // From row to row, less and less of each beneath what stays in sight.
    const edge = () => Math.max(COVERED, placeOf(headings).bottom);
    for (let row = 19; row > 5; row -= 1) {
      const next = control(`S${String(row)} TRUE`);
      const { top, height } = placeOf(next);
      window.scrollBy(0, top + (height * (row - 5)) / 15 - edge());
      await userEvent.tab({ shift: true });
      expect(focusedElement()).toBe(next);
      // WebKit scrolls to it a moment after.
      await expect.poll(() => placeOf(next).top - edge()).toBeGreaterThan(-1);
    }
  },
);

/** player/accessibility#Cell of a table reached by a screen reader user */
test("a row of a table is a group named by its statement, one stop of Tab, whose cells the arrow keys choose, each named by its heading", async () => {
  const { component, control } = await placeTable(1280);
  control("S1 TRUE").focus();
  await userEvent.tab();
  expect(focusedElement()).toBe(control("S2 TRUE"));
  await userEvent.keyboard("{ArrowRight}");
  await component.updateComplete;
  expect(focusedElement()).toBe(control("S2 FALSE"));
  await expect.element(control("S2 FALSE")).toBeChecked();
  expect(
    (await accessibleNodes())
      .filter(({ role }) => /^(?:radio|radiogroup|table|row|cell)$/.test(role))
      .map(({ role, name }) => `${role} ${name}`),
  ).toEqual([
    "radiogroup Mars has two moons",
    "radiogroup Mars has rings",
    ...["radio True", "radio False", "radio True", "radio False"],
  ]);
  await userEvent.tab();
  expect(focusedElement()?.closest(".row") ?? null).toBeNull();
});

/** player/accessibility#Arrow keys from right to left */
test("from right to left, the first column of answers stands at the right, and the left arrow key leads to the one on its left", async () => {
  // Of two, either arrow leads to the other.
  const { control } = await placeTable(1280, {
    answers: { TRUE: "True", FALSE: "False", OPEN: "Open" },
    direction: "rtl",
  });
  const [first, second] = [control("S1 TRUE"), control("S1 FALSE")];
  expect(placeOf(second).right).toBeLessThan(placeOf(first).left);
  first.focus();
  await userEvent.keyboard("{ArrowLeft}");
  expect(focusedElement()).toBe(second);
});

/** player/rendering#Choices to the right of what they match */
test("without a table, qti-choices-right shows each statement to the right of its answers, and first in the reading order", async () => {
  const { component, control, seen } = await placeTable(1280, {
    attributes: 'class="qti-choices-right"',
  });
  const [statement] = seen("Mars has two moons");
  const answer = placeOf(control("S1 FALSE"));
  expect(statement?.left).toBeGreaterThan(answer.right);
  expect(statement?.top).toBeLessThan(answer.bottom);
  const row = partOf(component, ".row", "row");
  expect(row.firstElementChild?.matches(".source")).toBe(true);
});
