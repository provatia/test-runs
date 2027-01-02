/** What the answers of an examination say of its questions. */
import type { ReleaseCounts } from "@provatia/platform-client";
import { expect, test } from "vitest";

import {
  judge,
  readAnswers,
} from "../../../../../src/screens/examinations/results/answers.ts";

const COLUMNS =
  "reference,name,attempt,attempt_id,question,last_question,title,item,version,opened,annulled,answer,right_answer,correct,score,maximum";

/** The answer of candidate `who` to question `question`, one of 1 point. */
function answered(
  who: number,
  question: number,
  isRight: boolean,
  answer = isRight ? "B" : "A",
) {
  return `${String(who)},Budi,1,att_${String(who)},${String(question)},,Mars,itm_${String(question)},1,true,false,${answer},B,${String(isRight)},${isRight ? "1" : "0"},1`;
}

/** The questions as the rows `rows` show them, where `keysToCheck` are. */
function judged(
  rows: readonly string[],
  keysToCheck: ReleaseCounts["keys_to_check"] = [],
) {
  return judge(readAnswers([COLUMNS, ...rows].join("\r\n")), keysToCheck);
}

// platform/staff-interface/results#Question with a wrong key
test("a question is named for its key where the platform has it in doubt, else for its share right of 30 answers or more", () => {
  const rowsOf = (count: number) =>
    Array.from({ length: count }, (_, who) => [
      answered(who, 1, who >= count / 2),
      answered(who, 2, who < count / 5),
      answered(who, 3, who > 0),
      answered(who, 4, who < count / 5),
      answered(who, 5, who < count / 2),
    ]).flat();
  const counted = { opened: 30, right: 6, corrected: false };
  const about = (item: number) => ({
    item: `itm_${String(item)}`,
    version: 1,
    title: "Mars",
  });
  const keysToCheck = [
    { ...counted, number: 1, key_doubted: true, question: about(1) },
    // Before the close, whoever reads no content is told the number alone.
    { ...counted, number: 4, key_doubted: true },
    { ...counted, number: 2, key_doubted: false, question: about(2) },
  ];
  const doubts = (count: number) =>
    judged(rowsOf(count), keysToCheck).questions.map(({ doubt }) => doubt);
  expect(doubts(30)).toEqual(["key", "hard", "easy", "key", undefined]);
  // The platform counts cancelled results too, which the sheet leaves out.
  expect(doubts(28).filter(Boolean)).toEqual(["key", "key"]);
});

// platform/staff-interface/results#Wrong key of a shuffled test
test("a question without a number is named for its key by its item", () => {
  // Every other candidate saw the second question first.
  const rows = Array.from({ length: 40 }, (_, who) =>
    [1, 2].map((item) =>
      answered(who, item, item === 1 || who < 4).replace(
        `,att_${String(who)},${String(item)},`,
        `,att_${String(who)},${String(who % 2 === 0 ? item : 3 - item)},`,
      ),
    ),
  ).flat();
  const { questions } = judged(rows, [
    {
      opened: 40,
      right: 4,
      key_doubted: true,
      corrected: false,
      question: { item: "itm_2", version: 1, title: "Tides" },
    },
  ]);
  expect(questions.map(({ question, doubt }) => [question, doubt])).toEqual([
    [undefined, "easy"],
    [undefined, "key"],
  ]);
});

// platform/staff-interface/results#Questions of a candidate with two attempts
test("an answer counts for the first attempt of its candidate, one never opened for nobody, and each says what the others have of the rest", () => {
  const { count, questions } = judged([
    answered(1, 1, true),
    answered(1, 2, true),
    answered(1, 1, false).replace(",1,att_1", ",2,att_9"),
    answered(1, 2, false).replace(",1,att_1", ",2,att_9"),
    answered(2, 1, false, ""),
    answered(2, 2, true),
    answered(3, 1, false).replace(",true,false,A,B,", ",false,false,,,"),
    answered(3, 2, false),
  ]);
  expect(count).toBe(8);
  expect(questions).toEqual([
    {
      question: 1,
      title: "Mars",
      isAnnulled: false,
      rightAnswer: "B",
      opened: 2,
      judged: 2,
      right: 1,
      score: 0.5,
      maximum: 1,
      restOfRight: 1,
      restOfOthers: 1,
      answers: [
        ["", 1],
        ["B", 1],
      ],
    },
    {
      question: 2,
      title: "Mars",
      isAnnulled: false,
      rightAnswer: "B",
      opened: 3,
      judged: 3,
      right: 2,
      score: 2 / 3,
      maximum: 1,
      restOfRight: 0.5,
      restOfOthers: 0,
      answers: [
        ["B", 2],
        ["A", 1],
      ],
    },
  ]);
});

// platform/staff-interface/results#Question without a greatest score
test("the share of the rest leaves out a question without a greatest score, and one that awaits its mark", () => {
  const { questions } = judged([
    // Budi has 1 of 1, 3 of 4, and 1 point of a question without a maximum.
    answered(1, 1, true),
    answered(1, 2, true).replace(/,1,1$/, ",3,4"),
    answered(1, 3, true).replace(/,1$/, ","),
    // Citra has 0 of 1, awaits the mark of 4, and has 0 points of the last.
    answered(2, 1, false),
    answered(2, 2, true).replace(/,1,1$/, ",,4"),
    answered(2, 3, false).replace(/,1$/, ","),
  ]);
  const rests = questions.map(({ restOfRight, restOfOthers }) => [
    restOfRight,
    restOfOthers,
  ]);
  expect(rests).toEqual([
    [3 / 4, undefined],
    // 1 of 1, and 0 of 1.
    [1 / 2, undefined],
    // 1 + 3 of 1 + 4, and 0 of 1.
    [4 / 5, 0],
  ]);
});

test("a question under another number for each candidate has none, and an essay neither a right answer nor its texts", () => {
  const essay = (who: number, question: number) =>
    `${String(who)},Budi,1,att_1,${String(question)},,Esai,itm_1,1,true,false,"{""base"":{""string"":""=1+1""}}",,,3,5`;
  const { questions } = judged([essay(1, 4), essay(2, 9)]);
  expect(questions).toEqual([
    {
      title: "Esai",
      isAnnulled: false,
      rightAnswer: "",
      opened: 2,
      judged: 0,
      score: 3,
      maximum: 5,
      answers: [],
    },
  ]);
});
