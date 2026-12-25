import type { Breaks } from "@provatia/attempt-controller";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import "../src/shell/breaks.ts";
import { focusOnceUpdated, SAVE_STATE_IN_INDICATOR } from "./support.ts";

/** What a story of the control for a break shows. */
interface Arguments {
  /** The candidate's breaks. */
  readonly breaks: Breaks;
  /** Whether the break would end a recording, which the control asks about. */
  readonly endsRecording: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
  /** Whether the control has the focus. */
  readonly focused: boolean;
}

type Story = StoryObj<Arguments>;

/**
 * The control as `story` describes it, at the start of a page in the story's
 * direction.
 */
function render(story: Arguments): HTMLElement {
  const page = document.createElement("div");
  page.dir = story.direction;
  const control = document.createElement("provatia-break-control");
  page.append(control);
  control.breaks = story.breaks;
  control.isRecording = () => story.endsRecording;
  if (story.endsRecording) {
    void control.updateComplete.then(() => {
      control.shadowRoot?.querySelector("button")?.click();
    });
  }
  if (story.focused) {
    focusOnceUpdated(control, (shown) =>
      shown.shadowRoot?.querySelector("button"),
    );
  }
  return page;
}

/**
 * `<provatia-break-control>` asks the host for a break, for a candidate who
 * is granted them, with a `provatia-take-break` event, and says once the time
 * of breaks is used up. The complete player places it in its toolbar, and
 * loads it with the first attempt that grants breaks.
 */
const META: Meta<Arguments> = {
  title: "Shell/Break control",
  component: "provatia-break-control",
  render,
  parameters: {
    absentStates: {
      selected: "The control starts a break, and is not on or off.",
      invalid: "The control takes no value that could be invalid.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": "While the attempt is suspended, no break is offered.",
      review: "A completed attempt has no breaks.",
    },
  },
  args: {
    breaks: { state: "none", secondsLeft: 600 },
    endsRecording: false,
    direction: "ltr",
    focused: false,
  },
};

export default META;

/** A break can be taken. */
export const Default: Story = {};

/** The control has the focus, as after the candidate tabs to it. */
export const Focused: Story = { args: { focused: true } };

/** The time of breaks is used up. */
export const Disabled: Story = {
  args: { breaks: { state: "none", secondsLeft: 0 } },
};

/** The candidate records an answer, which the break would end. */
export const EndsRecording: Story = { args: { endsRecording: true } };

/** The page is written right to left. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
