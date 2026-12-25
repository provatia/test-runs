import type { Supports } from "@provatia/kernel-client";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { DisplayOffer } from "../src/accessibility/display-offer.ts";
import { initialSupports } from "../src/index.ts";
import { loadDisplayPanel } from "../src/shell/display.ts";
import { focusOnceUpdated, onceUpdated } from "./support.ts";

/** What a story of "Display" shows. */
interface Arguments {
  /** The supports that the candidate's PNP document offers. */
  readonly offered: readonly string[];
  /** What the document holds. */
  readonly pnp: string;
  /** Whether the choices are open. */
  readonly open: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
  /** Whether the control has the focus. */
  readonly focused: boolean;
}

type Story = StoryObj<Arguments>;

/** The control as `story` describes it, which applies nothing it is asked for. */
function render(story: Arguments): HTMLElement {
  const supports: Supports = {
    active: [],
    offered: story.offered,
    prohibited: [],
  };
  const { document: read } = initialSupports(supports, pnpDocument(story.pnp));
  const page = document.createElement("div");
  page.dir = story.direction;
  const display = document.createElement("provatia-display");
  display.offer = new DisplayOffer(supports, read);
  display.addEventListener("provatia-choose-display", ({ choice }) => {
    display.choice = choice;
  });
  page.append(display);
  const control = () =>
    display.shadowRoot?.querySelector<HTMLElement>('[part="open"]');
  if (story.open) {
    onceUpdated(display, () => control()?.click());
  }
  if (story.focused) {
    focusOnceUpdated(display, control);
  }
  return page;
}

/**
 * `<provatia-display>` lets a candidate choose the size, the colours, and the
 * font of the question, of those that the PNP document activates or offers: one
 * control of the toolbar, which opens the choices and asks the host for each at
 * once with a `provatia-choose-display` event. The complete player places it in
 * its toolbar.
 */
const META: Meta<Arguments> = {
  title: "Shell/Display",
  component: "provatia-display",
  // They load as the control is first opened, and a story is shown whole.
  loaders: [loadDisplayPanel],
  render,
  parameters: {
    absentStates: {
      disabled:
        "A candidate whose PNP document allows none of it sees no control, so it is never unavailable.",
      invalid: "The control takes no value that could be invalid.",
    },
  },
  args: {
    offered: ["text-appearance"],
    pnp: "<text-appearance/>",
    open: false,
    direction: "ltr",
    focused: false,
  },
};

export default META;

/** The control as it stands in the toolbar. */
export const Default: Story = {};

/** The control has the focus, as after the candidate tabs to it. */
export const Focused: Story = { args: { focused: true } };

/** The choices are open: what is chosen has a border of its own. */
export const Selected: Story = { args: { open: true } };

/**
 * The PNP document names every support of the size and the colours, with a size,
 * colours, and spacing of its own.
 */
export const EveryChoice: Story = {
  args: {
    open: true,
    offered: ["magnification", "text-appearance"],
    pnp: '<magnification><all-content zoom-amount="1.75"/></magnification><text-appearance><font-color>#330000</font-color><background-color>#FFE4C4</background-color><letter-spacing>2</letter-spacing></text-appearance>',
  },
};

/** The choices on a phone, at the foot of the screen. */
export const SelectedNarrow: Story = {
  ...Selected,
  globals: { viewport: { value: "mobile1" } },
};

/** The page is written right to left. */
export const RightToLeft: Story = { args: { open: true, direction: "rtl" } };
