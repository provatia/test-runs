import type { AvailableMoves } from "@provatia/kernel-client";
import { expect, test } from "vitest";

import { ITEMS, movesWith } from "../../../samples/attempts.ts";
import {
  EndTestEvent,
  type ItemKey,
  NavigateEvent,
  type ProvatiaAnswerCheck,
} from "../../../src/index.ts";
import "../../../src/shell/later-components.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { placeInPage } from "../../placed-item.ts";

/** A page before the end at the last item, with `answered` and `flagged`. */
async function placed(
  answered: readonly string[],
  flagged: readonly string[] = [],
  moves: Partial<AvailableMoves> = {},
): Promise<ProvatiaAnswerCheck> {
  const check = document.createElement("provatia-answer-check");
  check.moves = movesWith({ next: false, previous: true, ...moves });
  check.answered = answered as ItemKey[];
  check.flagged = flagged as ItemKey[];
  check.position = "I4" as ItemKey;
  placeInPage(check);
  await check.updateComplete;
  return check;
}

/** The texts of the elements `selector` finds in `check`. */
function texts(check: ProvatiaAnswerCheck, selector: string): string[] {
  return [...(check.shadowRoot?.querySelectorAll(selector) ?? [])].map(
    (found) => found.textContent.replace(/\s+/g, " ").trim(),
  );
}

/** player/shell#Questions still open */
test("the page before the end counts those not answered and those flagged, and lists each with why it is", async () => {
  const check = await placed(["I1", "I3"], ["I1"]);
  expect(texts(check, "h2")).toEqual(["2 questions not answered, 1 flagged"]);
  expect(texts(check, "li")).toEqual([
    "Question 1 flagged Open",
    "Question 2 not answered Open",
    "Question 4 not answered Open",
  ]);
  const open = check.shadowRoot?.querySelector('li button[data-item="I2"]');
  expect(
    open
      ?.getAttribute("aria-labelledby")
      ?.split(" ")
      .map((id) =>
        check.shadowRoot
          ?.getElementById(id)
          ?.textContent.replace(/\s+/g, " ")
          .trim(),
      ),
  ).toEqual(["Open", "Question 2 not answered"]);
});

test("the page before the end counts no item that holds no interaction as not answered, but lists it once flagged", async () => {
  const instructions = { without_interaction: ["I1"] as ItemKey[] };
  const check = await placed(["I2", "I3", "I4"], [], instructions);
  expect([texts(check, "h2"), texts(check, "li")]).toEqual([
    ["Every question is answered"],
    [],
  ]);
  const flagged = await placed(["I2", "I3", "I4"], ["I1"], instructions);
  expect([texts(flagged, "h2"), texts(flagged, "li")]).toEqual([
    ["1 question flagged"],
    ["Question 1 flagged Open"],
  ]);
});

/** player/shell#End with an item answered in part */
test("the page before the end counts the questions of an item of several, and says how many of them are answered", async () => {
  const check = await placed(["I1", "I2", "I4"], ["I1"], {
    items: ["I1", "I2", "I3"] as ItemKey[],
  });
  check.questions = {
    I1: { count: 10, answered: 10 },
    I2: { count: 10, answered: 3 },
    I3: { count: 20, answered: 0 },
  };
  await check.updateComplete;
  expect([texts(check, "h2"), texts(check, "li")]).toEqual([
    ["27 questions not answered, 1 flagged"],
    [
      "Questions 1 to 10 flagged Open",
      "Questions 11 to 20 3 of 10 answered Open",
      "Questions 21 to 40 not answered Open",
    ],
  ]);
  // The end waits for an answer to each item, not to each of its questions.
  check.endWaits = true;
  check.answered = ["I1", "I2", "I3"] as ItemKey[];
  check.questions = { I3: { count: 20, answered: 1 } };
  await check.updateComplete;
  expect(texts(check, "button")).toContain("End the test");
});

test("the page before the end counts no item of no question, and names it by its title once flagged", async () => {
  const titled = { titles: { I1: "Petunjuk" } };
  const check = await placed(["I2"], [], titled);
  expect(texts(check, "h2")).toEqual(["2 questions not answered"]);
  expect(texts(check, "li")).toEqual([
    "Question 2 not answered Open",
    "Question 3 not answered Open",
  ]);
  check.flagged = ["I1"] as ItemKey[];
  await check.updateComplete;
  expect(texts(check, "li")[0]).toBe("Petunjuk flagged Open");
});

test("the page before the end names the questions of a second part by their numbers", async () => {
  const check = await placed(["I1", "I3", "I4"], [], { first_number: 11 });
  expect(texts(check, "li")).toEqual(["Question 12 not answered Open"]);
});

test("the heading of the page before the end leaves out what is none, in both languages", async () => {
  for (const [answered, flagged, english, indonesian] of [
    [["I1", "I2", "I3"], [], "1 question not answered", "1 soal belum dijawab"],
    [["I1"], [], "3 questions not answered", "3 soal belum dijawab"],
    [ITEMS, ["I1"], "1 question flagged", "1 soal ditandai"],
    [ITEMS, ["I1", "I4"], "2 questions flagged", "2 soal ditandai"],
    // One that is both counts as both.
    [
      ["I2", "I3"],
      ["I1"],
      "2 questions not answered, 1 flagged",
      "2 soal belum dijawab, 1 ditandai",
    ],
  ] as const) {
    const check = await placed(answered, flagged);
    expect(texts(check, "h2")).toEqual([english]);
    check.locale = INDONESIAN;
    await check.updateComplete;
    expect(texts(check, "h2")).toEqual([indonesian]);
  }
});

/** player/shell#Every question answered */
test("the page before the end says that every question is answered, and lists none", async () => {
  const check = await placed(ITEMS);
  expect(texts(check, "h2")).toEqual(["Every question is answered"]);
  expect(texts(check, "li")).toEqual([]);
  expect(texts(check, "button")).toEqual([
    "End the test",
    "Back to the questions",
  ]);
});

test("the page before the end asks for a question, for the end, and for the way back", async () => {
  const check = await placed(["I1", "I3", "I4"]);
  const asked: unknown[] = [];
  check.addEventListener(NavigateEvent.type, ({ move }) => asked.push(move));
  check.addEventListener(EndTestEvent.type, () => asked.push("end"));
  const buttons = [...(check.shadowRoot?.querySelectorAll("button") ?? [])];
  for (const button of buttons) {
    button.click();
  }
  const all = [
    { move: "item", item: "I2" },
    "end",
    { move: "item", item: "I4" },
  ];
  expect(asked).toEqual(all);
  check.busy = true;
  await check.updateComplete;
  for (const button of buttons) {
    button.click();
  }
  expect(asked).toEqual(all);
});

/** player/shell#Last question while a minimum time holds the end back */
test("the page before the end offers the end while the kernel holds it back", async () => {
  const check = await placed(["I1", "I2", "I3", "I4"], [], {
    end_test: false,
  });
  check.asked = "end";
  await check.updateComplete;
  const ended: Event[] = [];
  check.addEventListener(EndTestEvent.type, (event) => ended.push(event));
  check.shadowRoot?.querySelector<HTMLElement>('[part="end-test"]')?.click();
  expect(ended).toHaveLength(1);
});

/** player/shell#End of the test before its last part */
test("the page before the end of a part that another follows goes on to it, and leads to the page before the end of the test, which says that more follow", async () => {
  const check = await placed(ITEMS, [], { end_test_part: true });
  const asked: unknown[] = [];
  check.addEventListener(NavigateEvent.type, ({ move }) => asked.push(move));
  check.addEventListener(EndTestEvent.type, () => asked.push("end"));
  const press = async (part: string) => {
    check.shadowRoot
      ?.querySelector<HTMLElement>(`button[part="${part}"]`)
      ?.click();
    await check.updateComplete;
  };
  const page = () => texts(check, "h2, [part=check] > p, button");
  const ofPart = [
    "Every question is answered",
    "After that, you cannot come back to these questions.",
    "Go to the next part",
    "Back to the questions",
    "End the test",
  ];
  const ofTest = [
    "More questions follow",
    "If you end now, they stay unanswered, and you cannot change your answers.",
    "End the test",
    "Back to the questions",
    "Go to the next part",
  ];
  expect(page()).toEqual(ofPart);
  await press("to-end-test");
  expect(asked).toEqual([]);
  expect(page()).toEqual(ofTest);
  expect(check.shadowRoot?.activeElement?.localName).toBe("h2");
  await press("to-end-test-part");
  expect(page()).toEqual(ofPart);
  await press("to-end-test");
  // Asked for again after going back, the page is that of the part.
  await press("back");
  expect(page()).toEqual(ofPart);
  await press("end-test-part");
  await press("to-end-test");
  await press("end-test");
  expect(asked).toEqual([
    { move: "item", item: "I4" },
    { move: "end_test_part" },
    "end",
  ]);
});

/** player/shell#Next part before the minimum time */
test("the page before the end of a part that a minimum time holds offers the next part, and not the end of the test", async () => {
  const check = await placed(ITEMS, [], {
    end_test_part: true,
    end_test: false,
  });
  expect(texts(check, "button")).toEqual([
    "Go to the next part",
    "Back to the questions",
  ]);
});

test("the end asked for in a linear part that another follows is that of the test, and skips the rest of the part only from a page of its own", async () => {
  const check = await placed(["I4"], [], {
    items: [],
    next: true,
    end_test_part: true,
  });
  const page = () => texts(check, "h2, [part=check] > p, button");
  expect(page()).toEqual([
    "More questions follow",
    "If you end now, they stay unanswered, and you cannot change your answers.",
    "End the test",
    "Back to the question",
    "Go to the next part",
  ]);
  check.shadowRoot
    ?.querySelector<HTMLElement>('[part="to-end-test-part"]')
    ?.click();
  await check.updateComplete;
  expect(page()).toEqual([
    "More questions follow",
    "After that, you cannot come back to these questions.",
    "Go to the next part",
    "Back to the question",
    "End the test",
  ]);
});

test("the page before the end of a linear part says whether its last question is answered", async () => {
  const linear = { items: [], next: true, next_ends_test: true };
  expect(texts(await placed(["I4"], [], linear), "h2")).toEqual([
    "This was the last question",
  ]);
  const check = await placed([], [], linear);
  check.unanswered = true;
  await check.updateComplete;
  expect(texts(check, "h2")).toEqual(["You have not answered this question"]);
  // The flags of an earlier part, which has a list, are no matter of this one.
  expect(texts(await placed(["I4"], ["I1"], linear), "h2")).toEqual([
    "This was the last question",
  ]);
});

test("the page before the end takes the focus at its heading, in the locale's words and language", async () => {
  const check = await placed(["I1", "I2", "I3"]);
  check.locale = INDONESIAN;
  await check.updateComplete;
  check.focus();
  const heading = check.shadowRoot?.activeElement;
  expect(heading?.textContent.trim()).toBe("1 soal belum dijawab");
  expect(heading?.closest("[lang]")?.getAttribute("lang")).toBe("id");
});

/** player/shell#Next without an answer in a linear part */
test("the page before going on without an answer says that the question cannot be opened again, and leads on and back, in both languages", async () => {
  const check = await placed([], [], { items: [], end_test_part: true });
  check.asked = "move";
  check.unanswered = true;
  await check.updateComplete;
  expect(texts(check, "h2, [part=check] > p, button")).toEqual([
    "You have not answered this question",
    "Once you go on from a question, you cannot come back to it.",
    "Go on without an answer",
    "Back to the question",
  ]);
  const asked: unknown[] = [];
  check.addEventListener(NavigateEvent.type, ({ move }) => asked.push(move));
  for (const button of check.shadowRoot?.querySelectorAll("button") ?? []) {
    button.click();
  }
  expect(asked).toEqual([
    { move: "next" },
    { move: "item", item: check.position },
  ]);
  check.locale = INDONESIAN;
  await check.updateComplete;
  expect(texts(check, "h2, button")).toEqual([
    "Soal ini belum Anda jawab",
    "Lanjut tanpa menjawab",
    "Kembali ke soal",
  ]);
});

/** player/shell#End before the last question of a linear test */
test("the page before an end asked for while questions follow in a linear part says so, in both languages, whether the question is answered or not", async () => {
  const early = { items: [], next: true, next_ends_test: false };
  for (const answered of [["I4"], []]) {
    const check = await placed(answered, [], early);
    expect(texts(check, "h2")).toEqual(["More questions follow"]);
    expect(texts(check, "[part=check] > p")).toEqual([
      "If you end now, they stay unanswered, and you cannot change your answers.",
    ]);
    check.locale = INDONESIAN;
    await check.updateComplete;
    expect(texts(check, "h2")).toEqual(["Masih ada soal berikutnya"]);
  }
});

/** player/shell#End asked for with questions open */
test("where the end waits for every answer, the page lists those not answered, says when the end comes, and offers no end", async () => {
  const check = await placed(["I1", "I3"], [], { end_test_part: true });
  check.endWaits = true;
  await check.updateComplete;
  expect(texts(check, "h2")).toEqual(["2 questions not answered"]);
  expect(texts(check, "li")).toEqual([
    "Question 2 not answered Open",
    "Question 4 not answered Open",
  ]);
  expect(texts(check, "p")).toEqual([
    "You can end once every question is answered. If you do not know an answer, give the one you think best.",
  ]);
  expect(
    check.shadowRoot?.querySelectorAll(
      '[part="end-test"], [part="end-test-part"], [part^="to-end"]',
    ),
  ).toHaveLength(0);
  check.locale = INDONESIAN;
  await check.updateComplete;
  expect(texts(check, "p")).toEqual([
    "Tes bisa diakhiri setelah semua soal dijawab. Bila Anda tidak tahu jawabannya, berikan yang menurut Anda paling tepat.",
  ]);
});

/** player/shell#End that waits in a test with a time limit */
test("where the end waits for every answer and a time limit ends the test too, the page says so, and advises nobody to guess", async () => {
  const check = await placed(["I1", "I3"]);
  check.endWaits = true;
  check.endsWithTime = true;
  await check.updateComplete;
  expect(texts(check, "p")).toEqual([
    "You can end once every question is answered. The test also ends by itself when the time is up.",
  ]);
  check.answered = ITEMS;
  check.questionsFollow = true;
  check.locale = INDONESIAN;
  await check.updateComplete;
  expect(texts(check, "p")[0]).toContain(
    "Tes bisa diakhiri setelah semua soal dijawab. Tes juga berakhir sendiri saat waktu habis.",
  );
});

/** player/shell#End asked for while a stage is still to come */
test("where the end waits for every answer and a stage is still to come, the page says that more questions may follow, and leads to them in place of the end", async () => {
  const check = await placed(ITEMS, ["I2"], { next: true, end_test: false });
  check.endWaits = true;
  check.questionsFollow = true;
  await check.updateComplete;
  expect([
    texts(check, "h2"),
    texts(check, "li"),
    texts(check, ".actions button"),
  ]).toEqual([
    ["More questions may follow"],
    ["Question 2 flagged Open"],
    ["Next", "Back to the questions"],
  ]);
  const asked: unknown[] = [];
  check.addEventListener(NavigateEvent.type, ({ move }) => asked.push(move));
  check.shadowRoot?.querySelector<HTMLElement>('[part="go-on"]')?.click();
  expect(asked).toEqual([{ move: "next" }]);
  // One that is listed and not answered comes first.
  check.answered = ["I1", "I2", "I3"] as ItemKey[];
  await check.updateComplete;
  expect(texts(check, "h2")).toEqual(["1 question not answered, 1 flagged"]);
  expect(texts(check, ".actions button")).toEqual(["Back to the questions"]);
});

test("where no next question is open while a stage is still to come, the page says from where it is reached, and offers no end that the kernel would refuse", async () => {
  const check = await placed(ITEMS, [], { next: false, end_test: false });
  check.endWaits = true;
  check.questionsFollow = true;
  await check.updateComplete;
  expect(texts(check, "h2")).toEqual(["More questions may follow"]);
  expect(texts(check, "p")[0]).toContain(
    "open an earlier question and choose “Next” there",
  );
  expect(texts(check, ".actions button")).toEqual(["Back to the questions"]);
});

/** player/shell#Stage still to come where the end waits for nothing */
test("where a stage is still to come and the end waits for nothing, the page says that more questions may follow, from where they are reached, and that an end leaves them unanswered", async () => {
  const check = await placed(ITEMS, [], { next: true });
  check.questionsFollow = true;
  await check.updateComplete;
  expect(texts(check, "h2")).toEqual(["More questions may follow"]);
  expect(texts(check, "p")).toEqual([
    "If you end now, they stay unanswered, and you cannot change your answers.",
  ]);
  expect(texts(check, ".actions button")).toEqual([
    "End the test",
    "Back to the questions",
  ]);
  check.moves = movesWith({ next: false, previous: true });
  await check.updateComplete;
  expect(texts(check, "p")).toEqual([
    "To see them, open an earlier question and choose “Next” there. If you end now, they stay unanswered, and you cannot change your answers.",
  ]);
  // Where another part follows, the page of the test's end says so for sure.
  check.moves = movesWith({ next: true, end_test_part: true });
  await check.updateComplete;
  expect(texts(check, "h2, p")).toEqual([
    "More questions may follow",
    "After that, you cannot come back to these questions.",
  ]);
  check.shadowRoot?.querySelector<HTMLElement>('[part="to-end-test"]')?.click();
  await check.updateComplete;
  expect(texts(check, "h2")).toEqual(["More questions follow"]);
});

test("where the end waits for every answer and a minimum time alone holds it back, the page offers the end", async () => {
  const check = await placed(ITEMS, [], { next: true, end_test: false });
  check.endWaits = true;
  await check.updateComplete;
  expect(texts(check, ".actions button")).toEqual([
    "End the test",
    "Back to the questions",
  ]);
});

/** player/shell#Questions that take no answer any more */
test("where the end waits for every answer, the page asks for no question that takes none any more, and does not wait for it", async () => {
  const closed = { closed_unanswered: ["I2", "I4"] as ItemKey[] };
  const check = await placed(["I1"], [], closed);
  check.endWaits = true;
  await check.updateComplete;
  expect(texts(check, "h2")).toEqual(["1 question not answered"]);
  expect(texts(check, "li")).toEqual(["Question 3 not answered Open"]);
  expect(check.shadowRoot?.querySelector('[part="end-test"]')).toBeNull();
  check.answered = ["I1", "I3"] as ItemKey[];
  await check.updateComplete;
  expect(texts(check, "h2")).toEqual(["2 questions not answered"]);
  expect(texts(check, '[part="end-test"]')).toEqual(["End the test"]);
});

/** player/shell#End asked for at an unanswered question of a linear part */
test("where the end waits for every answer, the page offers no end at a question of a linear part that is not answered", async () => {
  const check = await placed([], [], { items: [], next_ends_test: true });
  check.endWaits = true;
  check.unanswered = true;
  await check.updateComplete;
  expect(texts(check, "h2")).toEqual(["You have not answered this question"]);
  expect(texts(check, "p")).toEqual([
    "You can end once every question is answered. If you do not know an answer, give the one you think best.",
  ]);
  expect(check.shadowRoot?.querySelector('[part="end-test"]')).toBeNull();
  check.unanswered = false;
  await check.updateComplete;
  expect(texts(check, '[part="end-test"]')).toEqual(["End the test"]);
});

/** player/shell#End once every question is answered */
test("where the end waits for every answer, the page offers the end once every question is answered", async () => {
  const check = await placed(["I1", "I2", "I3", "I4"], ["I2"]);
  check.endWaits = true;
  await check.updateComplete;
  expect(texts(check, '[part="end-test"]')).toEqual(["End the test"]);
});
