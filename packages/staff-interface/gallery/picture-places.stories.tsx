import type { Meta, StoryObj } from "@storybook/react-vite";
import { type ComponentProps, useState } from "react";

import { ENGLISH } from "../src/locales/english.ts";
import { LocaleContext } from "../src/locales/localization.tsx";
import {
  questionStrings,
  textEditorStrings,
} from "../src/locales/part-strings.ts";
import { PicturePlaces } from "../src/screens/item-bank/question/answers/picture-places.tsx";
import { DrawingFrame, FocusFrame } from "./support.tsx";

type Properties = ComponentProps<typeof PicturePlaces>;

/** The space between its parts, which the form of a question gives. */
const FORM = {
  display: "flex",
  flexDirection: "column",
  gap: "var(--provatia-semantic-space-gap-medium)",
} as const;

/** The places in the strings of a screen in English, which holds them. */
function Places(props: Properties) {
  const [picture, setPicture] = useState(props.picture);
  return (
    <LocaleContext value={{ language: "en", strings: ENGLISH }}>
      <DrawingFrame>
        <div style={FORM}>
          <PicturePlaces {...props} picture={picture} onChange={setPicture} />
        </div>
      </DrawingFrame>
    </LocaleContext>
  );
}

/**
 * `PicturePlaces` is a picture of a question with the places on it that
 * candidates choose, or put words on. Each is drawn, moved, and sized by a
 * pointer or by keys, or set by the numbers below. The picture and what is
 * drawn on it look in every variant as on a light page.
 */
const META: Meta<typeof PicturePlaces> = {
  title: "Controls/Places on a picture",
  component: PicturePlaces,
  loaders: [
    () => questionStrings.load("en"),
    () => textEditorStrings.load("en"),
  ],
  render: (args) => <Places {...args} />,
  parameters: {
    absentStates: {
      selected: "The place whose numbers are shown has a dark number.",
      disabled: "A question is written, or its page has no editor.",
      invalid: "Each field below the picture says what it lacks.",
      "right-to-left": "A picture is not turned with the page.",
    },
  },
  args: {
    picture: {
      file: "pendulum.svg",
      description: "A pendulum held aside",
      width: 320,
      height: 160,
      isMeasured: true,
      places: [
        {
          id: "p1",
          name: "The weight",
          shape: { shape: "circle", x: 246, y: 128, radius: 18 },
        },
        {
          id: "p2",
          name: "The support",
          shape: {
            shape: "rectangle",
            left: 96,
            top: 2,
            width: 128,
            height: 18,
          },
        },
      ],
      rights: ["p1"],
      choose: { least: "", greatest: "1", text: "" },
      bank: { words: [], shown: [] },
    },
    spent: [],
    language: "en",
    description: "Mark the right one.",
    place: (name) => name,
    faults: { isChecked: false, at: () => ({}) },
  },
};

export default META;

type Story = StoryObj<typeof PicturePlaces>;

/** A circle, whose numbers are shown, and a rectangle. */
export const Default: Story = {};

/** The circle with the focus, whose ring is around its lines. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector=".staff-picture-place">
      <Places {...args} />
    </FocusFrame>
  ),
};
