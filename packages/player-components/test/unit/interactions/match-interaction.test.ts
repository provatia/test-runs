import { activate, MODALITIES } from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import { placeInteraction, type Placement } from "../../placed-item.ts";

/** A match interaction of missions and bodies, bound to `cardinality`. */
function missions(cardinality: string, maxAssociations: number): string {
  return itemMarkup(
    `<qti-match-interaction response-identifier="RESPONSE" max-associations="${String(maxAssociations)}"><qti-prompt>Match the missions.</qti-prompt><qti-simple-match-set><qti-simple-associable-choice identifier="M" match-max="1">Mariner 4</qti-simple-associable-choice><qti-simple-associable-choice identifier="L" match-max="1">Luna 2</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="R1" match-max="2">Mars</qti-simple-associable-choice><qti-simple-associable-choice identifier="R2" match-max="1">The Moon</qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction>`,
    `<qti-response-declaration identifier="RESPONSE" cardinality="${cardinality}" base-type="directedPair"/>`,
  );
}

/**
 * The interaction of `markup`, placed as `shown` asks, and a way to find
 * the control of a pair.
 */
async function placeRows(markup: string, shown?: Placement) {
  const placed = await placeInteraction(
    markup,
    "provatia-match-interaction",
    shown,
  );
  const control = (pair: string) => {
    const found = placed.component.shadowRoot?.querySelector<HTMLElement>(
      `[data-pair="${pair}"]`,
    );
    if (!found) {
      throw new Error(`the interaction shows no control of ${pair}`);
    }
    return found;
  };
  return { ...placed, control };
}

/**
 * player/rendering#Match
 */
test("each source is a group of controls for the targets, and pressing one matches them or undoes their match", async () => {
  const { component, control, reported } = await placeRows(
    missions("multiple", 2),
  );
  const rows = [
    ...(component.shadowRoot?.querySelectorAll('.row[role="group"]') ?? []),
  ];
  expect(rows).toHaveLength(2);
  await userEvent.click(control("M R1"));
  await userEvent.click(control("L R2"));
  expect(reported.get("RESPONSE")).toEqual({
    list: {
      directedPair: [
        ["M", "R1"],
        ["L", "R2"],
      ],
    },
  });
  await component.updateComplete;
  expect(control("M R1").getAttribute("aria-pressed")).toBe("true");
  expect(control("L R1").getAttribute("aria-disabled")).toBe("true");
  await userEvent.click(control("M R1"));
  expect(reported.get("RESPONSE")).toEqual({
    list: { directedPair: [["L", "R2"]] },
  });
});

test("read-only, the controls of the pairs refuse the pointer, touch, and the keyboard, and keep the focus", async () => {
  const responses = { RESPONSE: { list: { directedPair: [["M", "R1"]] } } };
  const { component, control, reported } = await placeRows(
    missions("multiple", 0),
    { responses, readOnly: true },
  );
  for (const modality of MODALITIES) {
    for (const pair of ["M R1", "L R2"]) {
      await activate(control(pair), modality);
    }
  }
  expect(component.shadowRoot?.activeElement).toBe(control("L R2"));
  expect(
    ["M R1", "L R2"].map((pair) => control(pair).getAttribute("aria-pressed")),
  ).toEqual(["true", "false"]);
  for (const pair of ["M R1", "L R2"]) {
    expect(control(pair).getAttribute("aria-disabled")).toBe("true");
  }
  expect(component.response).toEqual(responses.RESPONSE);
  expect(reported).toEqual(new Map());
});

test("bound to a single pair, one match is made, and another is refused until it is undone", async () => {
  const { component, control, reported } = await placeRows(
    missions("single", 0),
  );
  await userEvent.click(control("L R2"));
  expect(reported.get("RESPONSE")).toEqual({
    base: { directedPair: ["L", "R2"] },
  });
  await component.updateComplete;
  control("M R1").click();
  expect(reported.get("RESPONSE")).toEqual({
    base: { directedPair: ["L", "R2"] },
  });
});
