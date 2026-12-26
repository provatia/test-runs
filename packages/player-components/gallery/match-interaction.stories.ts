import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { type InteractionArguments, showInteraction } from "./support.ts";

/** What a story of the match interaction shows. */
interface Arguments extends InteractionArguments {
  /** The interaction's markup, in an item body. */
  readonly body: string;
}

type Story = StoryObj<Arguments>;

/** Missions to match with the bodies they explored. */
const MISSIONS = `<qti-match-interaction response-identifier="RESPONSE" min-associations="1" max-associations="2"><qti-prompt>Match each mission with the body it explored.</qti-prompt><qti-simple-match-set><qti-simple-associable-choice identifier="M" match-max="1">Mariner 4</qti-simple-associable-choice><qti-simple-associable-choice identifier="L" match-max="1">Luna 2</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="R1" match-max="1">Mars</qti-simple-associable-choice><qti-simple-associable-choice identifier="R2" match-max="1">The Moon</qti-simple-associable-choice><qti-simple-associable-choice identifier="R3" match-max="1">Venus</qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction>`;

/** Four statements in Indonesian, each of them right or wrong. */
const STATEMENTS = `<qti-prompt>Tentukan benar atau salah setiap pernyataan tentang tata surya berikut.</qti-prompt><qti-simple-match-set><qti-simple-associable-choice identifier="S1" match-max="1">Bumi mengelilingi Matahari sekali dalam waktu sekitar 365 hari.</qti-simple-associable-choice><qti-simple-associable-choice identifier="S2" match-max="1">Bulan memancarkan cahayanya sendiri.</qti-simple-associable-choice><qti-simple-associable-choice identifier="S3" match-max="1">Gerhana bulan terjadi ketika Bumi berada di antara Matahari dan Bulan, sehingga bayangan Bumi jatuh pada permukaan Bulan.</qti-simple-associable-choice><qti-simple-associable-choice identifier="S4" match-max="1">Mars memiliki dua satelit alami.</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="B" match-max="4">Benar</qti-simple-associable-choice><qti-simple-associable-choice identifier="S" match-max="4">Salah</qti-simple-associable-choice></qti-simple-match-set>`;

/** An item renderer showing one match interaction. */
function render(story: Arguments): HTMLElement {
  return showInteraction(
    "provatia-match-interaction",
    story.body,
    ["multiple", "directedPair"],
    ".provatia-pick",
    story,
  );
}

/**
 * `<provatia-match-interaction>` shows a `qti-match-interaction` inside the
 * item renderer: each choice of its first set is a row holding a control
 * for each choice of its second, which the candidate presses to match the
 * two or to undo their match, up to `max-associations` and the `match-max`
 * of each choice.
 */
const META: Meta<Arguments> = {
  title: "Interactions/Match interaction",
  component: "provatia-match-interaction",
  render,
  args: {
    body: MISSIONS,
  },
};

export default META;

/** No match is made. */
export const Default: Story = {};

/** The first control has the focus, as after the candidate moves to it. */
export const Focused: Story = { args: { focused: true } };

/** One match is made. */
export const Selected: Story = {
  args: {
    responses: { RESPONSE: { list: { directedPair: [["M", "R1"]] } } },
  },
};

/**
 * The two matches allowed are made, each with a choice that matches once, so
 * neither row can take that of the other.
 */
export const Disabled: Story = {
  args: {
    responses: {
      RESPONSE: {
        list: {
          directedPair: [
            ["M", "R1"],
            ["L", "R2"],
          ],
        },
      },
    },
  },
};

/** The item body is written right to left. */
export const RightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar"><qti-match-interaction response-identifier="RESPONSE" max-associations="1"><qti-prompt>صِل المهمة بالجرم الذي استكشفته.</qti-prompt><qti-simple-match-set><qti-simple-associable-choice identifier="M" match-max="1">مارينر 4</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="R1" match-max="1">المريخ</qti-simple-associable-choice><qti-simple-associable-choice identifier="R2" match-max="1">القمر</qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction></div>`,
    responses: { RESPONSE: { list: { directedPair: [["M", "R1"]] } } },
  },
};

/**
 * The kernel refused the submission of the item for a constraint the
 * interaction declares no message for, so the locale's shows beneath it.
 */
export const Invalid: Story = {
  args: { brokenConstraints: { RESPONSE: ["min_associations"] } },
};

/**
 * Of the class `qti-match-tabular`, the statements are the rows of a table and
 * the answers its columns, and `data-first-column-header` heads the statements.
 */
export const Table: Story = {
  args: {
    body: `<div lang="id"><qti-match-interaction class="qti-match-tabular" data-first-column-header="Pernyataan" response-identifier="RESPONSE" max-associations="4">${STATEMENTS}</qti-match-interaction></div>`,
    responses: {
      RESPONSE: {
        list: {
          directedPair: [
            ["S1", "B"],
            ["S2", "S"],
          ],
        },
      },
    },
  },
};

/** On a phone the same table has no room, and each statement its answers. */
export const TableNarrow: Story = { args: Table.args ?? {} };

/**
 * A mission that takes two bodies has a checkbox in each cell. The first has its
 * two, and "The Moon" takes one mission, so that its third is refused.
 */
export const TableOfSeveral: Story = {
  args: {
    body: `<qti-match-interaction class="qti-match-tabular" response-identifier="RESPONSE" max-associations="4"><qti-prompt>Which of them did each mission reach?</qti-prompt><qti-simple-match-set><qti-simple-associable-choice identifier="M" match-max="2">Mariner 10</qti-simple-associable-choice><qti-simple-associable-choice identifier="L" match-max="2">Luna 2</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="R1" match-max="2">Mercury</qti-simple-associable-choice><qti-simple-associable-choice identifier="R2" match-max="2">Venus</qti-simple-associable-choice><qti-simple-associable-choice identifier="R3" match-max="1">The Moon</qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction>`,
    responses: {
      RESPONSE: {
        list: {
          directedPair: [
            ["M", "R1"],
            ["M", "R2"],
            ["L", "R3"],
          ],
        },
      },
    },
  },
};

/** The first column stands at the right in a table written right to left. */
export const TableRightToLeft: Story = {
  args: {
    body: `<div dir="rtl" lang="ar"><qti-match-interaction class="qti-match-tabular" data-first-column-header="العبارة" response-identifier="RESPONSE" max-associations="2"><qti-prompt>هل العبارة صحيحة أم خاطئة؟</qti-prompt><qti-simple-match-set><qti-simple-associable-choice identifier="S1" match-max="1">للمريخ قمران.</qti-simple-associable-choice><qti-simple-associable-choice identifier="S2" match-max="1">الشمس كوكب.</qti-simple-associable-choice></qti-simple-match-set><qti-simple-match-set><qti-simple-associable-choice identifier="T" match-max="2">صحيحة</qti-simple-associable-choice><qti-simple-associable-choice identifier="F" match-max="2">خاطئة</qti-simple-associable-choice></qti-simple-match-set></qti-match-interaction></div>`,
    responses: { RESPONSE: { list: { directedPair: [["S1", "T"]] } } },
  },
};
