import type { QtiValue } from "@provatia/kernel-client";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import {
  type InteractionArguments,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
  showInteraction,
} from "./support.ts";

/** What a story of the upload interaction shows. */
interface Arguments extends InteractionArguments {
  /** The prompt of the interaction. */
  readonly prompt: string;
}

type Story = StoryObj<Arguments>;

/** An item renderer showing one upload interaction that accepts a PDF. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-upload-interaction",
    `<qti-upload-interaction response-identifier="RESPONSE" type="application/pdf"><qti-prompt>${story.prompt}</qti-prompt></qti-upload-interaction>`,
    ["single", "file"],
    "#choose",
    story,
  );
}

/** A response holding the PDF `name`, of a few bytes. */
function chosen(name: string): Readonly<Record<string, QtiValue>> {
  return {
    RESPONSE: {
      base: {
        file: { name, mime: "application/pdf", data: btoa("%PDF-1.4") },
      },
    },
  };
}

/**
 * `<provatia-upload-interaction>` shows a `qti-upload-interaction` inside
 * the item renderer: a control that opens the browser's choice of a file,
 * and the name of the file chosen, of a type the interaction accepts; a
 * file of another type is refused with a message.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Upload interaction",
  component: "provatia-upload-interaction",
  render,
  parameters: {
    absentStates: {
      selected:
        "The name of the file chosen is shown beside the control, as the Chosen story does.",
      disabled: "Nothing disables the control.",
      invalid:
        "A file of a refused type is never recorded, so no response shows the message, which shows once a file is chosen, as no story does; the unit test of the component checks it.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the name of the file recorded, as the Chosen story does.",
    },
  },
  args: {
    prompt: "Upload your report on the moons of Mars as a PDF.",
  },
};

export default META;

/** No file is chosen. */
export const Default: Story = {};

/** The control has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** A file is chosen, and its name shown. */
export const Chosen: Story = {
  args: { responses: chosen("moons-of-mars.pdf") },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    prompt: "حمّل تقريرك عن قمري المريخ بصيغة PDF.",
    rightToLeft: true,
    responses: chosen("أقمار-المريخ.pdf"),
  },
};
