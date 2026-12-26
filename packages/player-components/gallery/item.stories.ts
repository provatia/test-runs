import {
  type Highlight,
  type HighlightId,
  MAX_HIGHLIGHTS,
} from "@provatia/attempt-controller";
import type {
  CatalogCard,
  ItemKey,
  QtiValue,
  ResponseId,
} from "@provatia/kernel-client";
import { pnpDocument } from "@provatia/kernel-testing/pnp-document";
import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { itemMarkup, RESPONSE_DECLARATION } from "../samples/items.ts";
import {
  inputWidthSamples,
  sharedCssSamples,
} from "../samples/shared-classes.ts";
import { readPnpDocument } from "../src/accessibility/pnp-document.ts";
import {
  defaultRegistry,
  interactionRenderer,
  Registry,
  RenderingFailedEvent,
} from "../src/index.ts";
import { bodyOf, focusOnceUpdated, onceUpdated } from "./support.ts";

/** Why the item renderer has no story of a state its components show. */
const SHOWN_BY_COMPONENTS =
  "The item renderer shows its content; the components inside it show this state.";

/** What a story of the item renderer shows. */
interface Arguments {
  /** The item body's content. */
  readonly body: string;
  /** The markup of the shared stimuli the item references. */
  readonly stimuli: readonly string[];
  /** The markup of the rubric blocks that apply at the item's position. */
  readonly rubricBlocks: readonly string[];
  /** The modal feedback the item as presented holds. */
  readonly modalFeedback: string;
  /** The responses recorded so far. */
  readonly responses: Readonly<Record<ResponseId, QtiValue>>;
  /** Whether the item takes no response, as in a review. */
  readonly readOnly: boolean;
  /** The supports turned on, by the names of their elements. */
  readonly supports: readonly string[];
  /** The supports a PNP document assigns, as its elements. */
  readonly pnp: string;
  /** The catalog cards the PNP document selects. */
  readonly catalogCards: readonly CatalogCard[];
  /**
   * The element of the item's components the candidate moved the focus to,
   * as a selector through one shadow root, if any.
   */
  readonly focused: string | undefined;
  /**
   * The control of the item's content the candidate pressed, as a
   * selector through one shadow root, if any.
   */
  readonly pressed: string | undefined;
  /** Whether what they pressed fails, as the download of a missing file. */
  readonly fails: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
  /** Whether the time spent on the item counts for its score. */
  readonly timeCounts: boolean;
  /** Whether the code of the item's choice interaction does not load. */
  readonly isUnloaded: boolean;
  /** Whether the first option the candidate confirms is final. */
  readonly finalOnceChosen: boolean;
  /** Whether the candidate has answered the item. */
  readonly answered: boolean;
  /** The item session's state, as the kernel gives it. */
  readonly status: "interacting" | "closed";
  /** The candidate's highlights, of the item `I1`. */
  readonly highlights: readonly Highlight[];
  /**
   * What the candidate does with them: opens the note of the first, or
   * chooses two words of the paragraph with the keyboard, and highlights
   * them.
   */
  readonly highlighting: "note" | "choosing" | "chosen" | undefined;
}

/** The renderers of an item whose choice interaction does not load. */
const UNLOADED = new Registry(defaultRegistry);
UNLOADED.define(
  "qti-choice-interaction",
  interactionRenderer("provatia-unloaded-interaction", () =>
    Promise.reject(new TypeError("Failed to fetch")),
  ),
);

/** A choice interaction of four planets, bound to `RESPONSE`. */
const PLANETS = `<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>Which planet is closest to the Sun?</qti-prompt><qti-simple-choice identifier="Mercury">Mercury</qti-simple-choice><qti-simple-choice identifier="Venus">Venus</qti-simple-choice><qti-simple-choice identifier="Earth">Earth</qti-simple-choice><qti-simple-choice identifier="Mars">Mars</qti-simple-choice></qti-choice-interaction>`;

/** A catalog card of `support` holding `resource`, as the kernel gives it. */
function cardOf(
  support: string,
  catalog: string,
  resource: string,
): CatalogCard {
  return {
    document: { kind: "item" },
    catalog,
    card: `<qti-card xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" support="${support}">${resource}</qti-card>`,
  };
}

type Story = StoryObj<Arguments>;

/**
 * The element of the content of `item` that `path` selects: a selector of
 * the content, ` >>> `, and a selector of the shadow root of what it found.
 */
function selected(item: HTMLElement, path: string): HTMLElement | undefined {
  const [host, selector] = path.split(" >>> ");
  return (
    bodyOf(item)
      ?.querySelector(host ?? "")
      ?.shadowRoot?.querySelector<HTMLElement>(selector ?? "") ?? undefined
  );
}

/** An item renderer showing an item whose body holds `story.body`. */
function render(story: Arguments): HTMLElement {
  const item = document.createElement("provatia-item");
  item.base = location.origin;
  item.registry = story.isUnloaded ? UNLOADED : defaultRegistry;
  item.markup = itemMarkup(
    story.body,
    RESPONSE_DECLARATION,
    story.modalFeedback,
  ).replace(
    'time-dependent="false"',
    `time-dependent="${String(story.timeCounts)}"`,
  );
  item.stimuli = story.stimuli.map((markup, index) => ({
    identifier: `stimulus-${String(index)}`,
    markup,
  }));
  item.rubricBlocks = story.rubricBlocks;
  item.responses = story.responses;
  item.readOnly = story.readOnly;
  item.finalOnceChosen = story.finalOnceChosen;
  item.answered = story.answered;
  item.status = story.status;
  item.supports = {
    names: new Set(story.supports),
    document: readPnpDocument(pnpDocument(story.pnp)),
  };
  item.catalogCards = story.catalogCards;
  item.itemKey = "I1" as ItemKey;
  item.highlights = story.highlights;
  item.dir = story.direction;
  if (story.fails) {
    // The tests look at a story once nothing in it is busy.
    item.ariaBusy = "true";
    item.addEventListener(RenderingFailedEvent.type, () => {
      item.ariaBusy = null;
    });
  }
  const { focused, pressed, highlighting } = story;
  if (highlighting === "note") {
    onceUpdated(item, () => {
      bodyOf(item)
        ?.querySelector<HTMLElement>('[role="button"][data-provatia-highlight]')
        ?.click();
    });
  } else if (highlighting !== undefined) {
    onceUpdated(item, () => {
      void item.highlight().then(() => {
        // Past the heading, to two words of the paragraph.
        const layout = item.shadowRoot?.querySelector(".layout");
        for (const shiftKey of [false, false, false, false, true]) {
          layout?.dispatchEvent(
            new KeyboardEvent("keydown", { key: "ArrowRight", shiftKey }),
          );
        }
        if (highlighting === "chosen") {
          layout?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
        }
      });
    });
  }
  if (focused !== undefined) {
    focusOnceUpdated(item, (shown) => selected(shown, focused));
  }
  if (pressed !== undefined) {
    onceUpdated(item, () => selected(item, pressed)?.click());
  }
  return item;
}

/**
 * `<provatia-item>` presents one item from its QTI markup, as the kernel's
 * candidate view gives it, with the responses recorded so far, the shared
 * stimuli it references beside it, and the rubric blocks that apply at its
 * position above it. It renders each QTI element with the renderer its
 * registry maps the element to, and dispatches each response the candidate
 * gives as a `ResponseChangedEvent`.
 */
const META: Meta<Arguments> = {
  title: "Content/Item",
  component: "provatia-item",
  render,
  parameters: {
    absentStates: {
      focused: SHOWN_BY_COMPONENTS,
      selected: SHOWN_BY_COMPONENTS,
      disabled: SHOWN_BY_COMPONENTS,
      invalid: SHOWN_BY_COMPONENTS,
    },
  },
  args: {
    stimuli: [],
    rubricBlocks: [],
    modalFeedback: "",
    responses: {},
    readOnly: false,
    supports: [],
    pnp: "",
    catalogCards: [],
    focused: undefined,
    pressed: undefined,
    fails: false,
    direction: "ltr",
    timeCounts: false,
    isUnloaded: false,
    finalOnceChosen: false,
    answered: false,
    status: "interacting",
    highlights: [],
    highlighting: undefined,
    body: `<h2>The inner planets</h2><p>Mercury, Venus, Earth, and Mars are the planets nearest the Sun. Each has a solid, rocky surface.</p><ul><li>Mercury has no moon.</li><li>Mars has two.</li></ul>`,
  },
};

export default META;

/** An item of text: a heading, a paragraph, and a list. */
export const Default: Story = {};

/** A highlight of the paragraph of `Default`, from `start` to `end`. */
function highlightOf(start: number, end: number, note = ""): Highlight {
  const paragraph =
    "Mercury, Venus, Earth, and Mars are the planets nearest the Sun. Each has a solid, rocky surface.";
  // The heading's text comes before the paragraph's.
  const offset = "The inner planets".length;
  return {
    id: `highlight-${String(start)}` as HighlightId,
    region: { kind: "item", identifier: "I1" },
    start: offset + start,
    end: offset + end,
    text: paragraph.slice(start, end),
    note,
  };
}

/** The candidate's highlights, of which the second has a note. */
const HIGHLIGHTS = [highlightOf(0, 14), highlightOf(76, 96, "Like Earth")];

/**
 * Text the candidate highlighted, marked by the highlighter and an
 * underline: the words themselves open the highlight, and end in a sign
 * where it has a note.
 */
export const Highlights: Story = {
  args: { highlights: HIGHLIGHTS, supports: ["note-taking-on-screen"] },
};

/**
 * The note of a highlight, open below it: the field of the note, which
 * says that notes stay on the device, and the control that takes the
 * highlight off.
 */
export const HighlightNote: Story = {
  args: {
    highlights: HIGHLIGHTS,
    supports: ["note-taking-on-screen"],
    highlighting: "note",
  },
};

/**
 * The candidate chooses words with the keyboard from "Highlight": the
 * words chosen are outlined, and the status says them. How words are
 * selected and chosen stands below, for as long.
 */
export const ChoosingWords: Story = {
  args: { highlights: HIGHLIGHTS, highlighting: "choosing" },
};

/** A highlight asked for of an attempt that holds as many as it may. */
export const NoMoreHighlights: Story = {
  args: {
    highlights: Array.from({ length: MAX_HIGHLIGHTS }, (_, index) => ({
      id: `highlight-${String(index)}` as HighlightId,
      region: { kind: "item", identifier: "I2" },
      start: 0,
      end: 4,
      text: "Mars",
      note: "",
    })),
    highlighting: "chosen",
  },
};

/**
 * The page and the item's content are written right to left, and a card's
 * file, whose name is Arabic, could not be downloaded.
 */
export const RightToLeft: Story = {
  args: {
    direction: "rtl",
    timeCounts: true,
    body: `<div dir="rtl" lang="ar"><h2>الكواكب الداخلية</h2><p data-catalog-idref="planets">عطارد والزهرة والأرض والمريخ هي الكواكب الأقرب إلى الشمس.</p></div>`,
    supports: ["braille"],
    catalogCards: [
      cardOf(
        "braille",
        "planets",
        '<qti-file-href mime-type="application/x-brf">/missing/كواكب.brf</qti-file-href>',
      ),
    ],
    pressed: "[data-download] >>> button",
    fails: true,
  },
};

/**
 * An item beside the shared stimulus it references, under a rubric block
 * of its section; the stimulus stands above the item where two columns do
 * not fit.
 */
export const Stimulus: Story = {
  args: {
    stimuli: [
      `<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="passage" title="The orbit of Mars"><qti-stimulus-body><h3>The orbit of Mars</h3><p>Mars takes 687 Earth days to orbit the Sun, nearly twice as long as Earth. Its orbit is more elongated than Earth's, so its distance from the Sun varies by about 42 million kilometres.</p></qti-stimulus-body></qti-assessment-stimulus>`,
    ],
    rubricBlocks: [
      `<qti-rubric-block xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" view="candidate" use="instructions"><qti-content-body><p>Read the passage before you answer.</p></qti-content-body></qti-rubric-block>`,
    ],
    body: `<p>How many Earth days does a year on Mars last, according to the passage?</p>`,
  },
};

/**
 * The item as presented after response processing, whose modal feedback
 * the dialog shows until the candidate continues.
 */
export const ModalFeedback: Story = {
  args: {
    body: `<p>A car travels 100 km in 2 hours. Its speed is 50 km/min.</p>`,
    modalFeedback: `<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="units" title="Units"><qti-content-body><p>Review the units of your answer: the car travels for hours, not minutes.</p></qti-content-body></qti-modal-feedback>`,
  },
};

/**
 * The item takes no response, as in a review: its choice shows the
 * response recorded, and its modal feedback follows its body.
 */
export const ReadOnly: Story = {
  args: {
    body: `<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>Which planet is known as the red planet?</qti-prompt><qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice><qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice></qti-choice-interaction>`,
    modalFeedback: `<qti-modal-feedback outcome-identifier="FEEDBACK" show-hide="show" identifier="right" title="Correct"><qti-content-body><p>Mars is the red planet.</p></qti-content-body></qti-modal-feedback>`,
    responses: {
      ["RESPONSE" as ResponseId]: { base: { identifier: "ChoiceB" } },
    },
    readOnly: true,
  },
};

/** The question of one option. */
const ONE_OPTION = `<qti-choice-interaction response-identifier="RESPONSE" max-choices="1"><qti-prompt>Which planet is known as the red planet?</qti-prompt><qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice><qti-simple-choice identifier="ChoiceB">Mars</qti-simple-choice><qti-simple-choice identifier="ChoiceC">Jupiter</qti-simple-choice></qti-choice-interaction>`;

/**
 * The first option the candidate confirms is final, which the item says
 * before they choose one.
 */
export const FinalOnceChosen: Story = {
  args: { body: ONE_OPTION, finalOnceChosen: true },
};

/**
 * The candidate chose Mars, which waits for the confirmation that names
 * it.
 */
export const FinalAwaitingConfirmation: Story = {
  args: {
    body: ONE_OPTION,
    finalOnceChosen: true,
    pressed:
      'provatia-choice-interaction >>> [data-choice-identifier="ChoiceB"]',
  },
};

/**
 * The candidate confirmed Mars, which is final: the other options are
 * unavailable.
 */
export const FinalAnswer: Story = {
  args: {
    body: ONE_OPTION,
    finalOnceChosen: true,
    answered: true,
    status: "closed",
    responses: {
      ["RESPONSE" as ResponseId]: { base: { identifier: "ChoiceB" } },
    },
  },
};

/**
 * The candidate confirmed Mars beside a recording, whose item stays open
 * for it: the other options are unavailable, and the recording still plays.
 */
export const FinalBesideRecording: Story = {
  args: {
    body: `<qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="2"><audio src="sounds/tone.wav"/></qti-media-interaction>${ONE_OPTION}`,
    finalOnceChosen: true,
    answered: true,
    responses: {
      ["RESPONSE" as ResponseId]: { base: { identifier: "ChoiceB" } },
    },
  },
};

/** The time spent on the item counts for its score, which a sentence says. */
export const TimeCounts: Story = {
  args: { body: PLANETS, timeCounts: true },
};

/**
 * The code of the interaction did not load, as without a connection, which
 * the candidate is told with a control that asks for it again.
 */
export const Unloaded: Story = {
  args: { body: `<p>Look at the sky.</p>${PLANETS}`, isUnloaded: true },
};

/**
 * Answer masking hides the content of each choice: its radio button stays
 * in the group, named by its place, beside the button that reveals it.
 */
export const MaskedChoices: Story = {
  args: { body: PLANETS, supports: ["answer-masking"] },
};

/**
 * The line reader highlights the line of the choice the focus is on: a band
 * that multiplies the colours beneath it, and in the dark variant one that
 * screens them.
 */
export const LineReader: Story = {
  args: {
    body: PLANETS,
    supports: ["line-reader"],
    focused: 'provatia-choice-interaction >>> [data-choice-identifier="Venus"]',
  },
};

/** Read-aloud offers a button that reads the item aloud. */
export const ReadAloud: Story = {
  args: {
    body: PLANETS,
    supports: ["spoken"],
    pnp: "<spoken><reading-type>computer-read-aloud</reading-type><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken>",
  },
};

/**
 * A term with a glossary entry shows a button named by the term, which the
 * candidate has pressed to show the definition.
 */
export const Glossary: Story = {
  args: {
    body: `<p>The orbit of Mars is <span data-catalog-idref="elliptical">elliptical</span>.</p>`,
    supports: ["glossary-on-screen"],
    catalogCards: [
      cardOf(
        "glossary-on-screen",
        "elliptical",
        "<qti-html-content><p>Shaped like a stretched circle.</p></qti-html-content>",
      ),
    ],
    pressed: '[data-support="glossary-on-screen"] >>> button',
  },
};

/**
 * A card of linguistic guidance is a note after the term, named by its
 * support.
 */
export const CardNote: Story = {
  args: {
    body: `<p>The orbit of Mars is <span data-catalog-idref="elliptical">elliptical</span>.</p>`,
    supports: ["linguistic-guidance"],
    catalogCards: [
      cardOf(
        "linguistic-guidance",
        "elliptical",
        "<qti-html-content><p>Elliptical means shaped like an ellipse.</p></qti-html-content>",
      ),
    ],
  },
};

/**
 * Magnification of all content by 2 shows the item and its controls twice
 * as large.
 */
export const Magnified: Story = {
  args: {
    body: PLANETS,
    supports: ["magnification"],
    pnp: '<magnification><all-content zoom-amount="2"/></magnification>',
  },
};

/**
 * Formulas in a sentence and on a line of their own: a root, brackets, and a
 * sum as tall as what they hold.
 */
export const Formulas: Story = {
  args: {
    body: `<p>The period of a pendulum is <math xmlns="http://www.w3.org/1998/Math/MathML"><mi>T</mi><mo>=</mo><mn>2</mn><mi>π</mi><msqrt><mfrac><mi>l</mi><mi>g</mi></mfrac></msqrt></math>.</p><math xmlns="http://www.w3.org/1998/Math/MathML" display="block"><mrow><mo>(</mo><mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr><mtr><mtd><mn>3</mn></mtd><mtd><mn>4</mn></mtd></mtr></mtable><mo>)</mo></mrow><mo>≠</mo><munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mi>n</mi></munderover><mfrac><mn>1</mn><msup><mi>i</mi><mn>2</mn></msup></mfrac></math>`,
  },
};

/**
 * Speech is suppressed for screen readers on a paragraph, which assistive
 * technology does not reach, and on the interaction and its choices, which
 * keep their names and their place in the order of focus.
 */
export const SuppressedSpeech: Story = {
  args: {
    body: `<p data-qti-suppress-tts="screen-reader">Figure 1</p><qti-choice-interaction response-identifier="RESPONSE" max-choices="1" data-qti-suppress-tts="screen-reader"><qti-prompt>Which planet is closest to the Sun?</qti-prompt><qti-simple-choice identifier="Mercury" data-qti-suppress-tts="screen-reader">Mercury</qti-simple-choice><qti-simple-choice identifier="Venus" data-qti-suppress-tts="all">Venus</qti-simple-choice></qti-choice-interaction>`,
  },
};

/**
 * Section 2.1 of the shared CSS: two bordered words between two others,
 * shown in each display, hidden, and hidden from sight alone.
 */
export const SharedDisplay: Story = {
  args: { body: sharedCssSamples("2.1") },
};

/** Section 2.2: a flex row of two words, turned to a column or grown. */
export const SharedFlex: Story = {
  args: { body: sharedCssSamples("2.2") },
};

/**
 * Section 2.3: a word in a bordered box, moved by each margin, or centred
 * by an automatic one.
 */
export const SharedMargin: Story = {
  args: { body: sharedCssSamples("2.3") },
};

/** Section 2.4: a bordered word with each padding inside its border. */
export const SharedPadding: Story = {
  args: { body: sharedCssSamples("2.4") },
};

/** Section 2.5: a word aligned to the start, centre, or end of its line. */
export const SharedAlignment: Story = {
  args: { body: sharedCssSamples("2.5") },
};

/**
 * Section 2.6: a word placed against a line that a tall box beside it
 * raises.
 */
export const SharedVerticalAlignment: Story = {
  args: { body: sharedCssSamples("2.6") },
};

/**
 * Section 2.7: a bar of each height in a column 24rem tall, so that a
 * fraction fills its share of the column.
 */
export const SharedHeight: Story = {
  args: { body: sharedCssSamples("2.7") },
};

/**
 * Section 2.8: a bar of each width, a fraction taking its share of the
 * item's width.
 */
export const SharedWidth: Story = {
  args: { body: sharedCssSamples("2.8") },
};

/** Section 2.9: a sentence whose first line each indent moves in. */
export const SharedTextIndent: Story = {
  args: { body: sharedCssSamples("2.9") },
};

/** Section 2.10: a list of three planets numbered or marked in each style. */
export const SharedListStyle: Story = {
  args: { body: sharedCssSamples("2.10") },
};

/**
 * Section 2.11: a row, each width of column, and each offset after a
 * first column; below 768 CSS pixels, columns stand one above another.
 */
export const SharedLayout: Story = {
  args: { body: sharedCssSamples("2.11") },
};

/** Section 2.12: an underlined and an italic word in a line of text. */
export const SharedPresentation: Story = {
  args: { body: sharedCssSamples("2.12") },
};

/** Section 2.13: a line in vertical writing, either way, or horizontal. */
export const SharedWritingMode: Story = {
  args: { body: sharedCssSamples("2.13") },
};

/**
 * Section 2.14: a word floated to either side of the text, or left in it,
 * a container that holds its float, and a box that clears floats.
 */
export const SharedFloat: Story = {
  args: { body: sharedCssSamples("2.14") },
};

/** Section 2.15: an upright word in vertical writing. */
export const SharedTextOrientation: Story = {
  args: { body: sharedCssSamples("2.15") },
};

/** Section 2.16: two figures set in the space of one vertical character. */
export const SharedTextCombineUpright: Story = {
  args: { body: sharedCssSamples("2.16") },
};

/**
 * The widths `qti-input-width-<n>` give a gap, a text entry, and an inline
 * choice: a box in a sentence, at least n characters and a target wide.
 */
export const SharedInputWidth: Story = {
  args: { body: inputWidthSamples() },
};
