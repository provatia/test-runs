/**
 * The texts of the interface that an item and its interactions show, on a page
 * laid out right to left.
 */
import { whenShown } from "@provatia/browser-testing/shadow-roots";
import type { QtiValue, ResponseId } from "@provatia/kernel-client";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../samples/items.ts";
import {
  defaultRegistry,
  interactionRenderer,
  type ProvatiaItem,
  Registry,
  RetrieveFileEvent,
} from "../../src/index.ts";
import { ENGLISH } from "../../src/locales/index.ts";
import { directionOf, placeItem } from "../placed-item.ts";

const { strings } = ENGLISH;

const IMAGE = '<img src="canvas.png" alt="Mars" width="300" height="200"/>';

const DRAWING = `<qti-drawing-interaction response-identifier="RESPONSE">${IMAGE}</qti-drawing-interaction>`;

/** A drawing that the kernel holds, whose bytes the host is asked for. */
const HELD_DRAWING: QtiValue = {
  base: { file: { mime: "image/png", id: "fil_1" } },
};

/** The options "Mars", "Phobos", and "Deimos", in Arabic, of the element `name`. */
const options = (name: string, attributes = "") =>
  Object.entries({ Mars: "المريخ", Phobos: "فوبوس", Deimos: "ديموس" })
    .map(
      ([identifier, word]) =>
        `<${name} identifier="${identifier}" ${attributes}>${word}</${name}>`,
    )
    .join("");

/** A registry whose choice interactions do not load. */
const OFFLINE = new Registry(defaultRegistry);
OFFLINE.define(
  "qti-choice-interaction",
  interactionRenderer("provatia-choice-interaction", () =>
    Promise.reject(new TypeError("Failed to fetch")),
  ),
);

function answer(item: ProvatiaItem, value: QtiValue): void {
  item.responses = { ["RESPONSE" as ResponseId]: value };
}

/** Presses the choices of `item` that `identifiers` name, one by one. */
async function press(item: ProvatiaItem, identifiers: readonly string[]) {
  for (const identifier of identifiers) {
    const choice = `[data-choice-identifier="${identifier}"]`;
    (await whenShown(item, choice)).click();
    await item.updateComplete;
  }
}

/** Chooses a file named `name` in the upload of `item`. */
async function upload(item: ProvatiaItem, name: string, type: string) {
  await userEvent.upload(
    await whenShown(item, 'input[type="file"]'),
    new File(["Mars"], name, { type }),
  );
}

const STATES: readonly {
  /** The state, as the test names it. */
  readonly state: string;
  readonly body: string;
  /** The cardinality and the base type of the response. */
  readonly response: readonly [string, string];
  readonly registry?: Registry;
  readonly reach?: (item: ProvatiaItem) => unknown;
  readonly texts: readonly string[];
}[] = [
  {
    state: "a choice past the maximum",
    body: `<qti-choice-interaction response-identifier="RESPONSE" max-choices="2">${options("qti-simple-choice")}</qti-choice-interaction>`,
    response: ["multiple", "identifier"],
    reach: (item) => press(item, ["Mars", "Phobos", "Deimos"]),
    texts: [strings.constraints.max_choices],
  },
  {
    state: "a choice that is matched already",
    body: `<qti-associate-interaction response-identifier="RESPONSE" max-associations="2">${options("qti-simple-associable-choice", 'match-max="1"')}</qti-associate-interaction>`,
    response: ["multiple", "pair"],
    reach: (item) => press(item, ["Mars", "Phobos", "Mars"]),
    texts: ["The choice “المريخ” is already matched with “فوبوس”."],
  },
  {
    state: "a count of characters",
    body: '<qti-extended-text-interaction response-identifier="RESPONSE" class="qti-counter-down" expected-length="12"/>',
    response: ["single", "string"],
    texts: ["12 characters left"],
  },
  {
    state: "a length in words",
    body: '<p><qti-text-entry-interaction response-identifier="RESPONSE" expected-length="5" data-length-hint="dashes"/></p>',
    response: ["single", "string"],
    texts: ["5 characters"],
  },
  {
    state: "a negative number",
    body: '<qti-slider-interaction response-identifier="RESPONSE" lower-bound="-10" upper-bound="10"/>',
    response: ["single", "integer"],
    reach: (item) => answer(item, { base: { integer: -5 } }),
    texts: ["-5", "-10"],
  },
  {
    state: "the keys of an image",
    body: `<qti-select-point-interaction response-identifier="RESPONSE">${IMAGE}</qti-select-point-interaction>`,
    response: ["single", "point"],
    texts: [strings.point.keys],
  },
  {
    state: "a drawing on its way",
    body: DRAWING,
    response: ["single", "file"],
    reach: (item) => {
      item.addEventListener(RetrieveFileEvent.type, (event) => {
        event.bytes = new Promise(() => undefined);
      });
      answer(item, HELD_DRAWING);
    },
    texts: [strings.drawing.keys, strings.drawing.loading],
  },
  {
    state: "a drawing that did not come",
    body: DRAWING,
    response: ["single", "file"],
    reach: (item) => answer(item, HELD_DRAWING),
    texts: [strings.item.unloaded],
  },
  {
    state: "a file chosen",
    body: '<qti-upload-interaction response-identifier="RESPONSE"/>',
    response: ["single", "file"],
    reach: (item) => upload(item, "2026 report.txt", "text/plain"),
    texts: [strings.upload.chosen, "2026 report.txt"],
  },
  {
    state: "a file refused",
    body: '<qti-upload-interaction response-identifier="RESPONSE" type="application/pdf"/>',
    response: ["single", "file"],
    reach: (item) => upload(item, "2026 report.txt", "text/plain"),
    texts: [strings.upload.refused],
  },
  {
    state: "a recording that does not load",
    body: '<qti-media-interaction response-identifier="RESPONSE" autostart="false"><audio src="missing.wav"/></qti-media-interaction>',
    response: ["single", "integer"],
    reach: async (item) =>
      userEvent.click(await whenShown(item, "[data-play]")),
    texts: [strings.media.unloaded],
  },
  {
    state: "an interaction that does not load",
    body: `<qti-choice-interaction response-identifier="RESPONSE">${options("qti-simple-choice")}</qti-choice-interaction>`,
    response: ["single", "identifier"],
    registry: OFFLINE,
    texts: [strings.item.unloaded],
  },
  {
    state: "a final answer to confirm",
    body: `<qti-choice-interaction response-identifier="RESPONSE">${options("qti-simple-choice")}</qti-choice-interaction>`,
    response: ["single", "identifier"],
    reach: async (item) => {
      item.finalOnceChosen = true;
      await whenShown(item, '[part="final-answer"]');
      await press(item, ["Mars"]);
    },
    texts: [
      "The first answer you confirm is final: choose an option, then confirm it.",
      "Confirm “المريخ” as your final answer",
    ],
  },
];

/**
 * player/design-system#English on a right-to-left page
 * player/rendering#Arabic choice named by an English message
 * player/rendering#Negative number in a right-to-left question
 */
test.each(STATES)(
  "$state is told of in English from left to right",
  async ({ body, response: [cardinality, type], registry, reach, texts }) => {
    const item = placeItem(
      itemMarkup(
        body,
        `<qti-response-declaration identifier="RESPONSE" cardinality="${cardinality}" base-type="${type}"/>`,
      ).replace('time-dependent="false"', 'time-dependent="true"'),
      registry,
    );
    item.base = new URL("/test/images/", location.origin).href;
    item.dir = "rtl";
    await reach?.(item);
    for (const text of [strings.item.timeCounts, ...texts]) {
      await expect.poll(() => directionOf(item, text)).toBe("ltr");
    }
  },
);
