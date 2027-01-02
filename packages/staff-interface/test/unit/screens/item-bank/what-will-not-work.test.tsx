/** What an import and the page of a question say will not work in it. */
import { expect, test } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../src/locales/item-bank/english.ts";
import { ContentScreen } from "../../../../src/screens/item-bank/content.tsx";
import { ImportPackage } from "../../../../src/screens/item-bank/import.tsx";
import {
  answerRequests,
  buttonOf,
  chooseFile,
  notEditable,
  press,
  refused,
  showScreen,
} from "../../../support.tsx";
import { stored } from "./question/support.tsx";

const { itemBank: WORDS, notChanged: NOT_CHANGED } = ITEM_BANK;

/** A question as an import returns it, with what is wrong with it. */
function imported(id: string, faults: object = {}): object {
  return {
    id,
    kind: "item",
    qti_identifier: id,
    title: `Question ${id}`,
    version: 1,
    companion_materials: [],
    unchanged: false,
    ...faults,
  };
}

/** The headings of what the import of `content` stored, each with its rows. */
async function listedAfterImport(content: readonly object[]) {
  answerRequests(() => Response.json({ content }, { status: 201 }));
  const { host } = showScreen(<ImportPackage />);
  const submit = buttonOf(host, ENGLISH.files.import);
  await chooseFile(submit, "package.zip");
  press(submit);
  await expect.poll(() => host.querySelector("h2")).not.toBeNull();
  return [...host.querySelectorAll("section")].map((section) => [
    section.querySelector("h2")?.textContent,
    ...[...section.querySelectorAll("li")].map(
      ({ textContent }) => textContent,
    ),
  ]);
}

/** platform/staff-interface/questions#Two of three questions to check */
test("an import lists what will not work before the rest, each with what is wrong", async () => {
  expect(
    await listedAfterImport([
      imported("q1"),
      imported("q2", { key_fault: "scores_nobody" }),
      imported("q3", {
        key_fault: "unmatched_key",
        companion_materials: ["calculator", "digital_material"],
      }),
    ]),
  ).toEqual([
    [
      "2 to check",
      "Question q2Nobody can score on it",
      "Question q3Its key has an answer that nobody can give \u00b7 Candidates do not get its materials",
    ],
    ["The rest", "Question q1Question, q1"],
  ]);
});

/** platform/staff-interface/questions#Nothing to check */
test("an import with nothing to check lists all under one heading", async () => {
  expect(await listedAfterImport([imported("q1"), imported("q2")])).toEqual([
    [WORDS.storedHeading, "Question q1Question, q1", "Question q2Question, q2"],
  ]);
});

/** platform/staff-interface/questions#Older package imported */
test("an import tells first what it put back to an earlier version, and last what was here", async () => {
  expect(
    await listedAfterImport([
      imported("q1", { unchanged: true }),
      imported("q2", { version: 2 }),
      imported("q3", { version: 3, restored_version: 1 }),
    ]),
  ).toEqual([
    [
      "1 put back to an earlier version",
      "Question q3The same as version 1Question, q3, version 3See version 2",
    ],
    ["The rest", "Question q2Question, q2, version 2"],
    ["Unchanged, as it was here", "Question q1Question, q1"],
  ]);
  const replaced = document.querySelector('a[href$="/q3/versions/2"]');
  expect(replaced?.getAttribute("aria-label")).toBe(
    "See version 2 of Question q3",
  );
});

/** platform/staff-interface/questions#Package of what is here */
test("an import of what is here already says that nothing is new", async () => {
  expect(
    await listedAfterImport([imported("q1", { unchanged: true })]),
  ).toEqual([["Unchanged, as it was here", "Question q1Question, q1"]]);
  expect(document.body.textContent).toContain(WORDS.nothingNew);
});

/** platform/staff-interface/actions#File that is no package */
test("an import of what is no package says which file to choose", async () => {
  answerRequests(() => refused(422, "invalid_content"));
  const { host } = showScreen(<ImportPackage />);
  const submit = buttonOf(host, ENGLISH.files.import);
  await chooseFile(submit, "package.zip");
  press(submit);
  await expect
    .poll(() => host.querySelector("[role=alert] p")?.textContent)
    .toBe(WORDS.unreadPackage);
});

const CANNOT = NOT_CHANGED.reasons.other;
const KEY = {
  variable: "RESPONSE",
  values: ["C"],
  options: ["A", "B"],
  line: 12,
  column: 9,
};

/** A question whose key names no option, and how its page says so. */
const WRONG_KEY = { key_fault: "scores_nobody", unmatched_keys: [KEY] };
const WRONG_KEY_SAID = [
  "Nobody can score on it. Its key names an option it does not have:",
  "C, while the options are A, B (at line 12, column 9).",
];

/**
 * The paragraphs and rows of each notice on the page of a question that is
 * `described` so and read as `question`.
 */
function noticesOf(
  described: object,
  question: () => object,
): () => (string | null)[][] {
  answerRequests((path) =>
    path.endsWith("/description")
      ? {
          title: "Phobos",
          question_kinds: ["choice"],
          outcomes: [],
          vendor_extensions: [],
          unmatched_keys: [],
          companion_materials: [],
          ...described,
        }
      : path.startsWith("/v1/questions/")
        ? question()
        : path.endsWith("/references") || path === "/v1/topics"
          ? { data: [] }
          : {
              id: "itm_1",
              kind: "item",
              title: "Phobos",
              qti_identifier: "phobos",
              version: 1,
              created_at: "2026-12-01T08:00:00Z",
            },
  );
  const { host } = showScreen(
    <ContentScreen id="itm_1" scopes={["content:read", "content:write"]} />,
  );
  return () =>
    [...host.querySelectorAll(".provatia-notice")].map((notice) =>
      [...notice.querySelectorAll("p, li")].map(
        ({ textContent }) => textContent,
      ),
    );
}

/** platform/staff-interface/questions#Grades from the lowest bound up */
test("the page of a version says which entries of a table no score reaches", async () => {
  const outcomes = [
    { identifier: "SCORE", maximum: 100 },
    { identifier: "GRADE", unreached_entries: ["50", "80"] },
  ];
  await expect
    .poll(noticesOf({ outcomes }, () => stored(1)))
    .toEqual([[WORDS.unreachedEntries("GRADE", "50, 80")]]);
});

/** platform/staff-interface/questions#Exact spelling after any */
test("the page of a version says which entries of a mapping no answer reaches", async () => {
  const hidden_entries = [{ variable: "RESPONSE", keys: ["York", "Leeds"] }];
  await expect
    .poll(noticesOf({ hidden_entries }, () => stored(1)))
    .toEqual([[WORDS.hiddenEntries("RESPONSE", "York, Leeds")]]);
});

/** A question that asks for more answers than a candidate may give. */
const EXCESS = {
  key_fault: "scores_nobody",
  unmatched_keys: [{ ...KEY, values: [], most: 2, options: ["A", "B", "C"] }],
};
const EXCESS_SAID = [
  "Nobody can score on it. Its key has more answers than a candidate may give:",
  "2 at most (at line 12, column 9).",
];

/**
 * platform/staff-interface/questions#Key that names no option
 * platform/staff-interface/questions#Key of three answers where two may be given
 */
test("the page of a question that is changed here says what is wrong with its key, and how it is corrected", async () => {
  await expect
    .poll(noticesOf(WRONG_KEY, () => stored(1)))
    .toEqual([[...WRONG_KEY_SAID, WORDS.keyRemedy]]);
  await expect
    .poll(noticesOf(EXCESS, () => stored(1)))
    .toEqual([[...EXCESS_SAID, WORDS.excessRemedy]]);
});

/**
 * platform/staff-interface/questions#Key that names no option
 * platform/staff-interface/questions#Key of a pair the wrong way round
 * platform/staff-interface/questions#Calculator that no candidate gets
 */
test.for<[string, object, readonly string[]]>([
  [
    "on which nobody can score",
    WRONG_KEY,
    [...WRONG_KEY_SAID, `${CANNOT} ${NOT_CHANGED.remedy}`],
  ],
  [
    "whose key is a pair the wrong way round",
    {
      key_fault: "scores_nobody",
      unmatched_keys: [{ ...KEY, values: ["G1 T1"], options: ["T1", "G1"] }],
    },
    [
      "Nobody can score on it. Its key has a pair that cannot be made, and may be the wrong way round:",
      "G1 T1 (at line 12, column 9).",
      `${CANNOT} ${NOT_CHANGED.remedy}`,
    ],
  ],
  [
    "whose key has three answers where two may be given",
    EXCESS,
    [...EXCESS_SAID, `${CANNOT} ${NOT_CHANGED.remedy}`],
  ],
  [
    "with two wrong keys, one for two reasons",
    {
      key_fault: "unmatched_key",
      unmatched_keys: [
        KEY,
        {
          variable: "PAIRS",
          values: ["G1 T1", "T1 G3"],
          options: ["T1", "G1"],
          line: 14,
          column: 9,
        },
      ],
    },
    [
      "Its key names an option it does not have:",
      "C, while the options are A, B (at line 12, column 9).",
      "T1 G3, while the options are T1, G1 (at line 14, column 9).",
      "Its key has a pair that cannot be made, and may be the wrong way round:",
      "G1 T1 (at line 14, column 9).",
      `${CANNOT} ${NOT_CHANGED.remedy}`,
    ],
  ],
  [
    "whose mapping gives nobody a point",
    { key_fault: "scores_nobody" },
    ["Nobody can score on it.", `${CANNOT} ${NOT_CHANGED.remedy}`],
  ],
  [
    "with a wrong key, a calculator, and a document",
    {
      key_fault: "unmatched_key",
      unmatched_keys: [{ ...KEY, values: ["C", "D"] }],
      companion_materials: [
        { kind: "calculator" },
        { kind: "digital_material", title: "Orbital periods" },
      ],
    },
    [
      "Its key names an option it does not have:",
      "C, D, while the options are A, B (at line 12, column 9).",
      WORDS.notGiven,
      "A calculator",
      "A document, Orbital periods",
      `${CANNOT} ${NOT_CHANGED.remedy}`,
    ],
  ],
  [
    "in which all works",
    {},
    [`${CANNOT} ${NOT_CHANGED.works} ${NOT_CHANGED.remedy}`],
  ],
])(
  "the page of a question %s that is not changed here says so in one notice",
  async ([, described, said]) => {
    const refused = () =>
      notEditable("qti-response-declaration is nothing a question holds");
    await expect.poll(noticesOf(described, refused)).toEqual([said]);
  },
);
