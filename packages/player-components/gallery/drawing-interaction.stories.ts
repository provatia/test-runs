import type { QtiValue } from "@provatia/kernel-client";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { RetrieveFileEvent } from "../src/events.ts";
import { itemMarkup } from "../samples/items.ts";
import { bodyOf, focusOnceUpdated, NO_CONSTRAINT } from "./support.ts";

/** What a story of the drawing interaction shows. */
interface Arguments {
  /** The prompt of the interaction. */
  readonly prompt: string;
  /** Whether the response holds a drawing of an arc. */
  readonly drawn: boolean;
  /**
   * How far the drawing has come that the kernel holds as the response, where
   * it holds one: on its way, or not given by the host.
   */
  readonly held: "loading" | "unloaded" | undefined;
  /** Whether the canvas has the focus, which shows the pen. */
  readonly focused: boolean;
  /** Whether the item body is written right to left, in Arabic. */
  readonly rightToLeft: boolean;
}

type Story = StoryObj<Arguments>;

/**
 * A response holding a PNG of the canvas, 300 by 200 pixels of paper, with
 * an arc drawn on it.
 */
function arc(): QtiValue {
  const canvas = document.createElement("canvas");
  canvas.width = 300;
  canvas.height = 200;
  const context = canvas.getContext("2d");
  if (context !== null) {
    context.fillStyle = "rgb(250 249 244)";
    context.fillRect(0, 0, 300, 200);
    context.strokeStyle = "rgb(29 86 174)";
    context.lineWidth = 3;
    context.beginPath();
    context.moveTo(40, 160);
    context.quadraticCurveTo(150, -20, 260, 160);
    context.stroke();
  }
  const [, data = ""] = canvas.toDataURL("image/png").split(",");
  return { base: { file: { mime: "image/png", data } } };
}

/** An item renderer showing one drawing interaction on a blank canvas. */
function render(story: Arguments): HTMLElement {
  const item = document.createElement("provatia-item");
  item.base = location.origin;
  const interaction = `<qti-drawing-interaction response-identifier="RESPONSE"><qti-prompt>${story.prompt}</qti-prompt><img src="images/canvas.png" alt="A blank canvas" width="300" height="200"/></qti-drawing-interaction>`;
  item.markup = itemMarkup(
    story.rightToLeft
      ? `<div dir="rtl" lang="ar">${interaction}</div>`
      : interaction,
    '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>',
  );
  const responses: Readonly<Record<string, QtiValue>> = story.drawn
    ? { RESPONSE: arc() }
    : story.held !== undefined
      ? { RESPONSE: { base: { file: { id: "fil_1", mime: "image/png" } } } }
      : {};
  item.responses = responses;
  if (story.held === "loading") {
    item.addEventListener(RetrieveFileEvent.type, (event) => {
      event.bytes = new Promise(() => undefined);
    });
  }
  if (story.focused) {
    focusOnceUpdated(item, (shown) =>
      bodyOf(shown)
        ?.querySelector("provatia-drawing-interaction")
        ?.shadowRoot?.querySelector("canvas"),
    );
  }
  return item;
}

/**
 * `<provatia-drawing-interaction>` shows a `qti-drawing-interaction` inside
 * the item renderer: a canvas on which the candidate draws lines by
 * dragging, or point by point by tapping or with the keyboard's pen, with
 * controls that end a line of points and clear the canvas. The response is
 * the canvas with its lines, in the format of its image.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Drawing interaction",
  component: "provatia-drawing-interaction",
  render,
  parameters: {
    absentStates: {
      selected:
        "The canvas shows the lines drawn, as the Drawn story does, and nothing is selected.",
      disabled: "Nothing disables the canvas.",
      invalid: NO_CONSTRAINT,
    },
  },
  args: {
    prompt: "Draw the path of a ball thrown on Mars.",
    drawn: false,
    held: undefined,
    focused: false,
    rightToLeft: false,
  },
};

export default META;

/** Nothing is drawn. */
export const Default: Story = {};

/** The canvas has the focus, which shows the pen at its centre. */
export const Focused: Story = { args: { focused: true } };

/** A drawing is recorded and shown on the canvas. */
export const Drawn: Story = { args: { drawn: true } };

/** The drawing that the kernel holds is on its way: no line is taken. */
export const Loading: Story = { args: { held: "loading" } };

/** The drawing did not come, and is asked for again at a press. */
export const Unloaded: Story = { args: { held: "unloaded" } };

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    prompt: "ارسم مسار كرة مقذوفة على المريخ.",
    drawn: true,
    rightToLeft: true,
  },
};
