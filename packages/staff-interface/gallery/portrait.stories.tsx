import type { Meta, StoryObj } from "@storybook/react-vite";

import { Button } from "../src/components/button.tsx";
import { Portrait } from "../src/components/portrait.tsx";
import { FACE, RightToLeftFrame } from "./support.tsx";

/** Why a portrait lacks the states of a control. */
const NO_CONTROL =
  "A portrait is a picture, and the button in its frame has its own states.";

/**
 * `Portrait` is a person's photo beside their name, in a frame that keeps
 * its place while the photo loads and says so where there is none, or where
 * there is one that did not load.
 */
const META: Meta<typeof Portrait> = {
  title: "Controls/Portrait",
  component: Portrait,
  parameters: {
    absentStates: {
      focused: NO_CONTROL,
      selected: NO_CONTROL,
      disabled: NO_CONTROL,
      invalid: NO_CONTROL,
    },
  },
  args: {
    src: FACE,
    alt: "Candidate's photo",
    missingText: "No photo held",
  },
};

export default META;

type Story = StoryObj<typeof Portrait>;

/** The photo, once it has loaded. */
export const Default: Story = {};

/** Where there is no photo at the address, as the API answers with 404. */
export const Missing: Story = {
  args: { src: "data:image/png;base64," },
};

/** Where a photo is held that did not load, as when the platform is busy. */
export const NotLoaded: Story = {
  args: {
    src: undefined,
    missingText: "Photo not loaded",
    retry: <Button variant="text">Try again</Button>,
  },
};

/** A portrait in a page laid out from right to left. */
export const RightToLeft: Story = {
  render: (args) => (
    <RightToLeftFrame>
      <Portrait {...args} />
    </RightToLeftFrame>
  ),
};
