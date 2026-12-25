import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { itemMarkup } from "../samples/items.ts";
import {
  GALLERY_ASSETS,
  NO_READ_ONLY,
  onceUpdated,
  SAVE_STATE_IN_INDICATOR,
} from "./support.ts";

/** What a story of the portable custom interaction shows. */
interface Arguments {
  /** The interaction markup, which the module shows above its field. */
  readonly markup: string;
  /** The label of the field, the interaction's `data-label`. */
  readonly label: string;
  /**
   * The message the module gives for an invalid response, its
   * `data-validity-message`, empty for the locale's.
   */
  readonly validityMessage: string;
  /** Whether the item renderer asks whether the response is valid. */
  readonly validated: boolean;
  /** Whether the item body is written right to left, in Arabic. */
  readonly rightToLeft: boolean;
}

type Story = StoryObj<Arguments>;

/**
 * An item renderer showing one portable custom interaction, bound to
 * `RESPONSE`, of the module of the player guide's example,
 * `content/moons/modules/moons.js`.
 */
function render(story: Arguments): HTMLElement {
  const item = document.createElement("provatia-item");
  item.base = location.origin;
  const interaction = `<qti-portable-custom-interaction response-identifier="RESPONSE" module="moons" custom-interaction-type-identifier="urn:fdc:example.org:pci:moons" data-label="${story.label}" data-validity-message="${story.validityMessage}"><qti-interaction-markup>${story.markup}</qti-interaction-markup></qti-portable-custom-interaction>`;
  item.markup = itemMarkup(
    story.rightToLeft
      ? `<div dir="rtl" lang="ar">${interaction}</div>`
      : interaction,
    '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="integer"/>',
  );
  item.portableCustomInteractions = [
    {
      response_identifier: "RESPONSE",
      properties: {
        label: story.label,
        validityMessage: story.validityMessage,
      },
      template_variables: {},
      context_variables: {},
      modules: {
        moons: {
          primary: {
            url: `${GALLERY_ASSETS}modules/moons.js`,
            wait_seconds: 7,
          },
        },
      },
    },
  ];
  if (story.validated) {
    // The interaction is constructed once the update completes, and its
    // answer is shown; nothing is lost when no submission follows.
    onceUpdated(item, () => {
      void item.reportValidity();
    });
  }
  return item;
}

/**
 * `<provatia-portable-custom-interaction>` shows a
 * `qti-portable-custom-interaction` inside the item renderer: the
 * interaction runs from its modules in a frame of its own, sandboxed in an
 * opaque origin, whose content security policy limits what it loads to
 * the delivery's assets. The content's code draws everything the frame
 * shows; below the frame, the component shows why the interaction calls
 * its response invalid when the item renderer asks.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Portable custom interaction",
  component: "provatia-portable-custom-interaction",
  render,
  parameters: {
    absentStates: {
      focused:
        "The focus is on an element the content's code draws in the frame, which shows it as the content styles it.",
      selected:
        "The content's code draws in the frame whatever the candidate selects.",
      disabled: "Nothing disables the interaction.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the interaction as the Default story does, drawn by the content's code: constructed with the state it last reported and the status review, or bound to its correct response with the status solution beside the correct responses, and nothing it reports is saved.",
    },
  },
  args: {
    markup: "<p>How many moons does Mars have?</p>",
    label: "Number of moons",
    validityMessage: "",
    validated: false,
    rightToLeft: false,
  },
};

export default META;

/** The interaction, with its markup and the field its module draws. */
export const Default: Story = {};

/**
 * The interaction calls its empty field invalid when asked, and the
 * component shows the message it gives.
 */
export const Invalid: Story = {
  args: { validityMessage: "Type a whole number", validated: true },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    markup: "<p>كم عدد أقمار المريخ؟</p>",
    label: "عدد الأقمار",
    rightToLeft: true,
  },
};
