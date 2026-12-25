import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { itemMarkup } from "../samples/items.ts";
import { SubmitItemEvent } from "../src/index.ts";
import {
  bodyOf,
  focusOnceUpdated,
  NO_READ_ONLY,
  SAVE_STATE_IN_INDICATOR,
} from "./support.ts";

/** What a story of the end-attempt interaction shows. */
interface Arguments {
  /** The body of the item, holding one end-attempt interaction. */
  readonly body: string;
  /** The modal feedback of the item's next state: the hint. */
  readonly hint: string;
  /** Whether the button has the focus. */
  readonly focused: boolean;
}

type Story = StoryObj<Arguments>;

/** The declaration of the response the button sets. */
const HINT_DECLARATION =
  '<qti-response-declaration identifier="HINT" cardinality="single" base-type="boolean"/>';

/**
 * An item renderer showing one end-attempt interaction; the submission the
 * button asks for shows the item in the state the kernel would present
 * next, with the hint as its modal feedback.
 */
function render(story: Arguments): HTMLElement {
  const item = document.createElement("provatia-item");
  item.base = location.origin;
  item.markup = itemMarkup(story.body, HINT_DECLARATION);
  item.addEventListener(SubmitItemEvent.type, () => {
    item.markup = itemMarkup(story.body, HINT_DECLARATION, story.hint);
  });
  if (story.focused) {
    focusOnceUpdated(item, (shown) =>
      bodyOf(shown)
        ?.querySelector("provatia-end-attempt-interaction")
        ?.shadowRoot?.querySelector("button"),
    );
  }
  return item;
}

/**
 * `<provatia-end-attempt-interaction>` shows a
 * `qti-end-attempt-interaction` inside the item renderer: a button, named
 * by the interaction's `title`, that asks the host to submit the item
 * through the interaction, by a `SubmitItemEvent` naming its response,
 * which the submission sets to `true`. The story stands in for the
 * kernel: activating the button shows the hint, as response processing
 * of the item would.
 */
const META: Meta<Arguments> = {
  title: "Interactions/End-attempt interaction",
  component: "provatia-end-attempt-interaction",
  render,
  parameters: {
    absentStates: {
      selected:
        "Activating the button submits the item, which the kernel then shows in its next state, so the button is never shown selected.",
      disabled: "Nothing disables the button.",
      invalid:
        "The response is true once the button is activated, and is never invalid.",
      held: SAVE_STATE_IN_INDICATOR,
      "held while the connection is lost": SAVE_STATE_IN_INDICATOR,
      saved: SAVE_STATE_IN_INDICATOR,
      refused: SAVE_STATE_IN_INDICATOR,
      "read-only": NO_READ_ONLY,
      review:
        "A review shows the item as submitted, and the button as the Default story does.",
    },
  },
  args: {
    body: '<p>Which planet is known as the red planet? <qti-end-attempt-interaction response-identifier="HINT" title="Show a hint"/></p>',
    hint: '<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="hint" title="Hint"><qti-content-body><p>Its surface is covered in iron oxide.</p></qti-content-body></qti-modal-feedback>',
    focused: false,
  },
};

export default META;

/** The button, in the running text. */
export const Default: Story = {};

/** The button has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    body: '<div dir="rtl" lang="ar"><p>ما الكوكب المعروف بالكوكب الأحمر؟ <qti-end-attempt-interaction response-identifier="HINT" title="أظهر تلميحًا"/></p></div>',
    hint: '<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="hint" title="تلميح"><qti-content-body><div dir="rtl" lang="ar"><p>سطحه مغطى بأكسيد الحديد.</p></div></qti-content-body></qti-modal-feedback>',
  },
};
