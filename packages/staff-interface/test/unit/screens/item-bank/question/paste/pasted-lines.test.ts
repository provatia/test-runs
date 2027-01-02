/** That no line of a pasted text is lost without a word. */
import * as fc from "fast-check";
import { expect, test } from "vitest";
import type { Block } from "../../../../../../src/screens/item-bank/question/paste/reading/blocks.ts";
import { blocksOf } from "../../../../../../src/screens/item-bank/question/paste/reading/reading.ts";

/** A line that is of no question, and the empty ones around it. */
const note = fc.option(
  fc
    .record({
      words: fc.constantFrom("ULANGAN @", "(UN @)", "Skor: @", "Lihat @."),
      above: fc.constantFrom("", "\n"),
      below: fc.constantFrom("", "\n"),
    })
    .map(({ words, above, below }) => `${above}${words}${below}`),
);

/** A question, what stands around it, and what is left out before it. */
const asked = fc.record({
  before: note,
  /**
   * How far its number is from that of the one before it: never as far as that
   * it could be the next step of an explanation.
   */
  step: fc.constantFrom(1, 3),
  /** What stands between its options and its answer. */
  within: note,
  answer: fc.option(fc.constantFrom("Jawaban: A", "Kunci: B", "Jawaban B")),
  explanation: fc.constantFrom(
    [],
    ["Pembahasan: Sebab @."],
    ["Pembahasan: Sebab @.", "Juga @."],
    ["Pembahasan:", "1. Hitung @.", "2. Bagi @."],
  ),
});

/** The lines of a paper, in which each `@` is a word of its own. */
const paper = fc
  .record({
    questions: fc.array(asked, { minLength: 1, maxLength: 4 }),
    areAbove: fc.boolean(),
    /** Whether the answer of a question that was not copied stands last. */
    hasMore: fc.boolean(),
  })
  .map(({ questions, areAbove, hasMore }) => {
    let number = 0;
    const lines = questions.flatMap((question) => {
      number += question.step;
      const answers = question.answer === null ? [] : [question.answer];
      return [
        question.before,
        ...(areAbove ? answers : []),
        ...[`${number}. Apa @?`, "A. @", "B. @", question.within],
        ...(areAbove ? [] : answers),
        ...(question.answer === null ? [] : question.explanation),
      ];
    });
    let word = 0;
    return [...lines, areAbove && hasMore ? "Jawaban: A" : null]
      .filter((line) => line !== null)
      .join("\n")
      .replaceAll("@", () => `w${(word += 1)}.`);
  });

/** What a candidate or an author reads of `block`. */
function saidIn(block: Block): string {
  return block.kind === "unread"
    ? block.start
    : JSON.stringify([block.question, block.unclear]);
}

/** How many answers `blocks` hold: right, not clear, or named as not read. */
function answersIn(blocks: readonly Block[]): number {
  return blocks
    .map((block) =>
      block.kind === "unread"
        ? (block.start.match(/(?:Jawaban|Kunci):? [AB]/g)?.length ?? 0)
        : block.question.right.length ||
          (block.unclear?.split(" / ").length ?? 0),
    )
    .reduce((sum, count) => sum + count, 0);
}

/** platform/staff-interface/questions#Line between the options and the answer */
/** platform/staff-interface/questions#Answer beneath a title */
test("each line of a paper is in a question or named, each question is one of its own, and no text holds an answer", async () => {
  await fc.assert(
    fc.property(paper, (text) => {
      const blocks = blocksOf(text);
      const said = blocks.map(saidIn);
      // Longer ones are named by their first words.
      fc.pre(!said.some((words) => words.endsWith("\u2026")));
      const lost = (text.match(/w\d+\./g) ?? []).filter(
        (word) => !said.some((words) => words.includes(word)),
      );
      expect(lost).toEqual([]);
      expect(answersIn(blocks)).toBe(
        text.match(/(?:Jawaban|Kunci):? [AB]/g)?.length ?? 0,
      );
      for (const block of blocks) {
        if (block.kind === "question") {
          const { text: asks, explanation = "" } = block.question;
          expect(asks).not.toMatch(/Jawaban|Kunci/);
          expect(asks).not.toMatch(/Apa.*Apa/s);
          expect(explanation).not.toContain("Apa");
        }
      }
    }),
    { numRuns: 1000 },
  );
});
