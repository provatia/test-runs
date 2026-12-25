import type { Meta, StoryObj } from "@storybook/web-components-vite";

import type { ToggledSupport } from "../src/index.ts";
import "../src/shell/support-toggle.ts";
import { focusOnceUpdated } from "./support.ts";

/** What a story of the support toggle shows. */
interface Arguments {
  /** The support the toggle turns on and off. */
  readonly support: ToggledSupport;
  /** Whether the support is on. */
  readonly on: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
  /** Whether the toggle has the focus. */
  readonly focused: boolean;
}

type Story = StoryObj<Arguments>;

/**
 * A support toggle as `story` describes it, at the start of a page in the
 * story's direction.
 */
function render(story: Arguments): HTMLElement {
  const page = document.createElement("div");
  page.dir = story.direction;
  const toggle = document.createElement("provatia-support-toggle");
  page.append(toggle);
  toggle.support = story.support;
  toggle.isOn = story.on;
  toggle.addEventListener("provatia-toggle-support", (event) => {
    toggle.isOn = event.isOn;
  });
  if (story.focused) {
    focusOnceUpdated(toggle, (shown) =>
      shown.shadowRoot?.querySelector("button"),
    );
  }
  return page;
}

/**
 * `<provatia-support-toggle>` turns a support the candidate's PNP document
 * activates or offers on and off: a toggle button named by the support,
 * pressed while the support is on, which asks the host for the other state
 * with a `provatia-toggle-support` event. The complete player places one
 * in its toolbar for each such support the components apply.
 */
const META: Meta<Arguments> = {
  title: "Shell/Support toggle",
  component: "provatia-support-toggle",
  render,
  parameters: {
    absentStates: {
      disabled:
        "A support the PNP document prohibits has no toggle, so a toggle is never unavailable.",
      invalid: "The toggle takes no value that could be invalid.",
    },
  },
  args: {
    support: "line-reader",
    on: false,
    direction: "ltr",
    focused: false,
  },
};

export default META;

/** The line reader, off. */
export const Default: Story = {};

/** The toggle has the focus, as after the candidate tabs to it. */
export const Focused: Story = { args: { focused: true } };

/** The line reader, on. */
export const Selected: Story = { args: { on: true } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
