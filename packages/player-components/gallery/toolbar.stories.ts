import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { BUTTON } from "@provatia/tokens/parts/button";

import { focusOnceUpdated, SAVE_STATE_IN_INDICATOR } from "./support.ts";

/** What a story of the toolbar shows. */
interface Arguments {
  /** The names of the tools the host places in the toolbar. */
  readonly tools: readonly string[];
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
  /** Whether the first tool has the focus. */
  readonly focused: boolean;
}

type Story = StoryObj<Arguments>;

/** Why the toolbar has no story of a state its tools show. */
const SHOWN_BY_TOOLS =
  "The toolbar holds the host's tools, which show their own state.";

// The part a host's tool wears to look as the player's own controls do.
document.adoptedStyleSheets.push(BUTTON);

/** A tool of the host, a button that wears the part `button`. */
function tool(name: string): HTMLButtonElement {
  const button = document.createElement("button");
  button.textContent = name;
  button.className = "provatia-button";
  return button;
}

/** A toolbar holding a button for each tool of `story`. */
function render(story: Arguments): HTMLElement {
  const toolbar = document.createElement("provatia-toolbar");
  toolbar.dir = story.direction;
  toolbar.append(...story.tools.map(tool));
  if (story.focused) {
    focusOnceUpdated(toolbar, (shown) =>
      shown.querySelector<HTMLElement>("button"),
    );
  }
  return toolbar;
}

/**
 * `<provatia-toolbar>` holds the tools the host supplies, which the order
 * of focus reaches once: the arrow keys move the focus among them in the
 * direction of the text, and Home and End to the first and the last. The
 * tools are the host's own elements, styled by the host.
 */
const META: Meta<Arguments> = {
  title: "Shell/Toolbar",
  component: "provatia-toolbar",
  render,
  parameters: {
    absentStates: {
      selected: SHOWN_BY_TOOLS,
      disabled: SHOWN_BY_TOOLS,
      invalid: "The toolbar takes no value that could be invalid.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": SHOWN_BY_TOOLS,
      review:
        "The toolbar shows whichever tools the host places in it, in a review as during the attempt.",
    },
  },
  args: {
    tools: ["Calculator", "Ruler", "Periodic table"],
    direction: "ltr",
    focused: false,
  },
};

export default META;

/** Three tools of the host. */
export const Default: Story = {};

/** The first tool has the focus, as after the candidate tabs to it. */
export const Focused: Story = { args: { focused: true } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
