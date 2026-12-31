import type { Meta, StoryObj } from "@storybook/react-vite";
import { useState } from "react";

import { ENGLISH } from "../src/locales/english.ts";
import { LocaleContext } from "../src/locales/localization.tsx";
import { textEditorStrings } from "../src/locales/part-strings.ts";
import {
  TextEditor,
  type TextEditorProps,
} from "../src/screens/item-bank/question/text/text-editor.tsx";
import { DrawingFrame, FocusFrame } from "./support.tsx";

/** The editor in the strings of a screen in English, which holds its text. */
function Editor(props: TextEditorProps) {
  const [value, setValue] = useState(props.value);
  return (
    <LocaleContext value={{ language: "en", strings: ENGLISH }}>
      <TextEditor {...props} value={value} onChange={setValue} />
    </LocaleContext>
  );
}

/**
 * `TextEditor` is a field for a text of a question. It holds the markup a
 * question may have, whether typed, pasted, or made with its buttons, which
 * are one stop of the Tab key.
 */
const META: Meta<typeof TextEditor> = {
  title: "Controls/Text editor",
  component: TextEditor,
  loaders: [() => textEditorStrings.load("en")],
  render: (args) => <Editor {...args} />,
  parameters: {
    absentStates: {
      disabled: "A question is written, or its page has no editor.",
      selected: "A text editor holds the text typed, and no selection.",
    },
  },
  args: {
    label: "Question",
    language: "en",
    value: "<p>Which planet is known as the <strong>red</strong> planet?</p>",
  },
};

export default META;

type Story = StoryObj<typeof TextEditor>;

/** A text with a bold word. */
export const Default: Story = {};

/** A text with the focus, whose ring is around its buttons too. */
export const Focused: Story = {
  render: (args) => (
    <FocusFrame selector="[role=textbox]">
      <Editor {...args} />
    </FocusFrame>
  ),
};

/** A text that is refused, with the reason. */
export const Invalid: Story = {
  args: { value: "", errorMessage: "Write the question." },
};

/** Each markup the buttons make. */
export const Markup: Story = {
  args: {
    value:
      '<p>Free fall on <em>Mars</em> is 3.7 m/s<sup>2</sup>, and its <span class="qti-underline">ice</span> is H<sub>2</sub>O.</p><p>The period is <math xmlns="http://www.w3.org/1998/Math/MathML"><semantics><mrow><mi>T</mi><mo>=</mo><mn>2</mn><mi>π</mi><msqrt><mfrac><mi>l</mi><mi>g</mi></mfrac></msqrt></mrow><annotation encoding="application/x-tex">T=2\\pi\\sqrt{\\frac{l}{g}}</annotation></semantics></math>.</p><ul><li>First</li><li>Second</li></ul><ol><li>One</li><li>Two</li></ol><table><tr><th>Planet</th><th>Moons</th></tr><tr><td>Mars</td><td>2</td></tr></table>',
  },
};

/** A picture drawn for a light page, and below the text what it shows. */
export const Picture: Story = {
  render: (args) => (
    <DrawingFrame>
      <Editor {...args} />
    </DrawingFrame>
  ),
  args: {
    value: '<p><img src="pendulum.svg" alt="A pendulum held aside"/></p>',
  },
};

/** A text of one line, such as an option. */
export const Line: Story = {
  args: { label: "Option A", value: "Mars", isLine: true },
};

/** A text in a language written from right to left. */
export const RightToLeft: Story = {
  args: { language: "ar", value: "<p>ما الكوكب المعروف بالكوكب الأحمر؟</p>" },
};

/** A paragraph, a word, and an item of a list in another language each. */
export const OtherLanguages: Story = {
  args: {
    value:
      '<p>Read this sentence.</p><p xml:lang="ar" dir="rtl">ذَهَبَ أَحْمَدُ إِلَى الْمَكْتَبَةِ.</p><p>What does <span xml:lang="ar" dir="rtl">الْمَكْتَبَةِ</span> mean, <span xml:lang="id" dir="ltr">perpustakaan</span> or something else?</p><ol><li>library</li><li xml:lang="ar" dir="rtl">مكتبة</li></ol>',
  },
};
