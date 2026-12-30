import type { Assembly, QuestionSet } from "@provatia/platform-client";
import { expect, test } from "vitest";

import {
  changed,
  type Draft,
  hasOtherRules,
  newDraft,
  partsOf,
  scoresShownBy,
  sectionOf,
} from "../../../../../src/screens/item-bank/assembly/draft.ts";
import {
  assemblyOf,
  draftOf,
  pointersOf,
  questionSetOf,
  sectionOfStored,
} from "../../../../../src/screens/item-bank/assembly/request.ts";

/** An assembly of two test parts, as the API returns one. */
const ASSEMBLY = {
  title: "Tryout 1",
  navigation_mode: "linear",
  explanations_shown: "after_test",
  time_limit_seconds: 5400,
  scores_shown: { total_label: "Total", each: "section" },
  score_scale: "points",
  parts: [
    {
      title: "Penalaran",
      qti_identifier: "PU",
      sections: [
        {
          title: "Linear equations",
          qti_identifier: "S1",
          time_limit_seconds: 2550,
          items: [{ item: "itm_q1" }, { item: "itm_q2", version: 2 }],
          shuffle: true,
          select: 1,
        },
        {
          title: "Quadratics",
          qti_identifier: "S2",
          items: [{ item: "itm_q3" }],
          shuffle: false,
        },
      ],
    },
    {
      title: "Literasi",
      qti_identifier: "P1",
      sections: [
        {
          title: "Reading",
          qti_identifier: "S3",
          items: [{ item: "itm_q4" }],
          shuffle: false,
        },
      ],
    },
  ],
} as const;

/** `Stated` with each member it may leave out, at any depth. */
type Whole<Stated> = Stated extends object
  ? { [Member in keyof Stated]-?: Whole<NonNullable<Stated[Member]>> }
  : Stated;

/** The labels a test is given that states none. */
const PROPOSED = { total: "Total", withoutTopic: "Other" };

/** `assembly` as it is sent: a section that is not shuffled does not say so. */
function withoutDefaults(assembly: object): unknown {
  return JSON.parse(
    JSON.stringify(assembly).replaceAll(',"shuffle":false', ""),
  );
}

/** The items of each section of `draft`. */
function items(draft: Draft): string[][] {
  return draft.sections.map((section) => section.items.map(({ item }) => item));
}

/** The key of the item `item` of `draft`. */
function keyOf(draft: Draft, item: string): string {
  const found = draft.sections
    .flatMap((section) => section.items)
    .find((each) => each.item === item);
  if (found === undefined) {
    throw new Error(`no section holds ${item}`);
  }
  return found.key;
}

test("an assembly is sent as it was returned, leaving out what it does not state", () => {
  const sent = assemblyOf(draftOf(ASSEMBLY, PROPOSED));
  expect(sent).toEqual(withoutDefaults(ASSEMBLY));
});

test("a test revised in its title alone keeps everything an assembly can state", () => {
  const instructions = "<p>Read each question twice.</p>";
  const rules = {
    tries: 3,
    may_skip: false,
    may_be_incomplete: false,
    may_comment: true,
    may_read_again: false,
    may_read_explanations: false,
    may_read_solutions: false,
  };
  const others = {
    tries: 1,
    may_skip: true,
    may_be_incomplete: true,
    may_comment: false,
    may_read_again: true,
    may_read_explanations: true,
    may_read_solutions: true,
  };
  const whole = {
    title: "Tryout 1",
    navigation_mode: "linear",
    explanations_shown: "after_each_item",
    time_limit_seconds: 90,
    least_time_seconds: 30,
    instructions,
    scores_shown: {
      total_label: "Jumlah",
      each: "topic",
      without_topic_label: "Lainnya",
    },
    score_scale: "points",
    pass_score: 2.5,
    pass_label: "Passed",
    parts: [
      {
        title: "Penalaran",
        qti_identifier: "PU",
        rules,
        sections: [
          {
            title: "Linear equations",
            qti_identifier: "S1",
            time_limit_seconds: 90,
            instructions,
            pass_score: 0.5,
            rules: others,
            items: [{ item: "itm_q1", version: 2 }],
            shuffle: true,
            select: 1,
          },
        ],
      },
    ],
  } as const satisfies Whole<Assembly>;
  const draft = changed(draftOf(whole, PROPOSED), {
    kind: "settings",
    settings: { title: "Tryout 2" },
  });
  expect(assemblyOf(draft)).toEqual({ ...whole, title: "Tryout 2" });
});

/** platform/staff-interface/tests#Title of a test whose score is withheld */
test("a changed title never changes what candidates are shown", () => {
  const { scores_shown: ofSections, parts, ...others } = ASSEMBLY;
  const [first, second] = parts;
  const [section, ...rest] = first.sections;
  const label = { pass_label: "Lulus" };
  const ofSection = [
    { ...first, sections: [{ ...section, pass_score: 1 }, ...rest] },
    second,
  ];
  const passMarks = [
    { parts },
    { pass_score: 2.5, parts },
    { ...label, pass_score: 2.5, parts },
    { parts: ofSection },
    { ...label, parts: ofSection },
  ];
  const scores = [
    {},
    { scores_shown: { total_label: "Jumlah" } },
    { scores_shown: ofSections },
    {
      scores_shown: {
        total_label: "Jumlah",
        each: "topic" as const,
        without_topic_label: "Umum",
      },
    },
  ];
  for (const passMark of passMarks) {
    for (const shown of scores) {
      const stated: Assembly = { ...others, ...passMark, ...shown };
      const sent = assemblyOf(
        changed(draftOf(stated, PROPOSED), {
          kind: "settings",
          settings: { title: "Tryout 2" },
        }),
      );
      expect(withoutDefaults(sent)).toEqual(
        withoutDefaults({ ...stated, title: "Tryout 2" }),
      );
    }
  }
});

test("a test that states no scores keeps the total in view once it has a pass mark", () => {
  const { scores_shown: ofSections, ...stated } = ASSEMBLY;
  const draft = changed(draftOf(stated, PROPOSED), {
    kind: "settings",
    settings: { passScore: "2" },
  });
  expect(scoresShownBy(draft)).toBe("total");
  expect(assemblyOf(draft)).toHaveProperty("scores_shown", {
    total_label: ofSections.total_label,
  });
});

test("a time limit is entered in minutes, or in minutes and seconds", () => {
  const draft = draftOf(ASSEMBLY, PROPOSED);
  expect([
    draft.timeLimit,
    ...draft.sections.map(({ timeLimit }) => timeLimit),
  ]).toEqual(["90", "42:30", "", ""]);
});

test("rules that would hold nobody where answers are sent together are kept in the draft and not sent", () => {
  const [first] = ASSEMBLY.parts;
  const rules = {
    tries: 3,
    may_skip: false,
    may_be_incomplete: false,
    may_comment: true,
  };
  const [section] = first.sections;
  const draft = draftOf(
    {
      ...ASSEMBLY,
      explanations_shown: "after_each_item",
      parts: [{ ...first, rules, sections: [{ ...section, rules }] }],
    },
    PROPOSED,
  );
  const after = changed(draft, {
    kind: "settings",
    settings: { explanations: "after_test" },
  });
  expect(after.sections[0]?.rules).toEqual(rules);
  expect(assemblyOf(after)).toHaveProperty("parts.0.rules", {
    may_comment: true,
  });
  expect(assemblyOf(after)).not.toHaveProperty("parts.0.sections.0.rules");
});

/** platform/staff-interface/tests#Rule stated through the API */
test("a rule that a test part states holds in each of its sections, and in one that is added", () => {
  const [first, second] = ASSEMBLY.parts;
  const draft = draftOf(
    {
      ...ASSEMBLY,
      parts: [second, { ...first, rules: { may_read_again: false } }],
    },
    PROPOSED,
  );
  const sent = assemblyOf(changed(draft, { kind: "add section" }));
  const rules = { may_read_again: false };
  expect(sent).toMatchObject({
    parts: [{}, { rules, sections: [{}, {}, {}] }],
  });
  for (const part of ["0", "1.sections.0", "1.sections.2"]) {
    expect(sent).not.toHaveProperty(`parts.${part}.rules`);
  }
  expect(draft.sections.map((section) => section.rules)).toEqual([
    {},
    rules,
    rules,
  ]);
  expect(hasOtherRules(rules, draft)).toBe(true);
  expect(hasOtherRules({ may_comment: true }, draft)).toBe(false);
});

/** platform/staff-interface/tests#Section that closes the one before */
test("a test part begins with each section that closes the one before", () => {
  const bare = newDraft(PROPOSED, [sectionOf(["itm_1"])]);
  const two = changed(bare, { kind: "add section" });
  expect(partsOf(two.sections)).toHaveLength(1);
  const closed = changed(two, {
    kind: "section",
    section: two.sections[1]?.key ?? "",
    settings: { title: "Essay", closesBefore: true },
  });
  expect(assemblyOf(closed)).toMatchObject({
    parts: [{ sections: [{ title: "" }] }, { sections: [{ title: "Essay" }] }],
  });
  // The section that becomes the first has none before it to close.
  const moved = changed(closed, { kind: "move section", from: 1, to: 0 });
  expect(assemblyOf(moved)).toMatchObject({
    parts: [{ sections: [{ title: "Essay" }] }, { sections: [{ title: "" }] }],
  });
});

test("the only section has the title of the test until it is given one", () => {
  const draft = changed(newDraft(PROPOSED, [sectionOf(["itm_1"])]), {
    kind: "settings",
    settings: { title: "Moons" },
  });
  const sent = assemblyOf(draft);
  expect(sent).toMatchObject({ parts: [{ sections: [{ title: "Moons" }] }] });
  expect(draftOf(sent as Assembly, PROPOSED).sections[0]?.title).toBe("");
  // One of two says itself that it has none.
  expect(assemblyOf(changed(draft, { kind: "add section" }))).toMatchObject({
    parts: [{ sections: [{ title: "" }, { title: "" }] }],
  });
});

/** The draft of a test of the parts P1, P2, and so on, its sections a letter each. */
function draftOfParts(parts: string): Draft {
  const [first] = ASSEMBLY.parts;
  const [, section] = first.sections;
  const stated = parts.split("|").map((titles, index) => ({
    title: `Part ${String(index + 1)}`,
    qti_identifier: `P${String(index + 1)}`,
    sections: Array.from(titles, (title) => ({
      ...section,
      title,
      qti_identifier: `S-${title}`,
    })),
  }));
  return draftOf({ ...ASSEMBLY, parts: stated }, PROPOSED);
}

/** The test parts `draft` is sent with, such as `P1:AB|P2:C`. */
function sentParts(draft: Draft): string {
  const { parts } = assemblyOf(draft) as Assembly;
  return parts
    .map(({ qti_identifier: id = "new", sections }) => {
      const titles = sections.map((each) =>
        "title" in each ? each.title : "",
      );
      return `${id}:${titles.join("")}`;
    })
    .join("|");
}

/**
 * platform/staff-interface/tests#First section of a test part removed
 * platform/staff-interface/tests#Section that closed the one before removed
 */
test.for([
  ["AB|C", "A", "P1:B|P2:C"],
  ["A|BC", "A", "P2:BC"],
  ["A|BC", "B", "P1:A|P2:C"],
  ["AB|CD|E", "C", "P1:AB|P2:D|P3:E"],
  ["AB|CD|E", "D", "P1:AB|P2:C|P3:E"],
  ["A|B|C", "B", "P1:A|P3:C"],
] as const)(
  "the test parts %s without the section %s are %s, and are again as they were once it is returned",
  ([parts, title, left]) => {
    const draft = draftOfParts(parts);
    const { sections: before } = draft;
    const section = before.find((each) => each.title === title);
    if (section === undefined) {
      throw new Error(`no section is titled ${title}`);
    }
    const removed = changed(draft, {
      kind: "remove section",
      section: section.key,
    });
    expect(sentParts(removed)).toBe(left);
    expect(
      changed(removed, { kind: "return section", section, before }),
    ).toEqual(draft);
  },
);

/** platform/staff-interface/tests#Two sections of the second test part change places */
test.for([
  ["AB|C", 0, "P1:BA|P2:C"],
  ["A|BC", 1, "P1:A|P2:CB"],
  ["AB|CD", 2, "P1:AB|P2:DC"],
  ["AB|CD", 1, "P1:AC|P2:BD"],
  ["A|B|C", 0, "P2:B|P1:A|P3:C"],
  ["A|BC", 0, "P2:B|P1:AC"],
] as const)(
  "of the test parts %s, the section %i and the next change places: %s, and back",
  ([parts, from, after]) => {
    const draft = draftOfParts(parts);
    const to = from + 1;
    const moved = changed(draft, { kind: "move section", from, to });
    expect(sentParts(moved)).toBe(after);
    const back = changed(moved, { kind: "move section", from: to, to: from });
    expect(sentParts(back)).toBe(sentParts(draft));
  },
);

test("a test part that is parted keeps its title and identifier, and the new one has neither", () => {
  const draft = draftOfParts("AB");
  const parted = changed(draft, {
    kind: "section",
    section: draft.sections[1]?.key ?? "",
    settings: { closesBefore: true },
  });
  expect(sentParts(parted)).toBe("P1:A|new:B");
  expect(assemblyOf(parted)).toHaveProperty("parts.0.title", "Part 1");
  expect(assemblyOf(parted)).not.toHaveProperty("parts.1.title");
});

/** platform/test-assembly#Test part titled by its sections */
test("a test part that is called by its sections states no title, so that it takes those of any section renamed", () => {
  const [{ sections }] = ASSEMBLY.parts;
  const stated = (title?: string) => {
    const part = { sections, ...(title === undefined ? {} : { title }) };
    return assemblyOf(draftOf({ ...ASSEMBLY, parts: [part] }, PROPOSED));
  };
  for (const title of [undefined, "Linear equations, Quadratics"]) {
    expect(stated(title)).not.toHaveProperty("parts.0.title");
  }
  expect(stated("Linear equations")).toHaveProperty(
    "parts.0.title",
    "Linear equations",
  );
});

test("a number that is none is sent as entered, for the API to refuse", () => {
  const draft = draftOf(ASSEMBLY, PROPOSED);
  expect(assemblyOf({ ...draft, timeLimit: "90 minutes" })).toHaveProperty(
    "time_limit_seconds",
    "90 minutes",
  );
  expect(assemblyOf({ ...draft, timeLimit: " " })).not.toHaveProperty(
    "time_limit_seconds",
  );
});

/** platform/staff-interface/tests#Section scores chosen */
test("candidates read the total, and by choice each section or each topic, with the name of what has none", () => {
  const choose = (draft: Draft, scoresShown: Draft["scoresShown"]) =>
    assemblyOf(changed(draft, { kind: "settings", settings: { scoresShown } }));
  const bare = newDraft(PROPOSED, [sectionOf(["itm_1"])]);
  expect(assemblyOf(bare)).toHaveProperty("scores_shown", {
    total_label: "Total",
  });
  expect(choose(bare, "section")).toHaveProperty("scores_shown", {
    total_label: "Total",
    each: "section",
  });
  expect(choose(bare, "topic")).toHaveProperty("scores_shown", {
    total_label: "Total",
    each: "topic",
    without_topic_label: "Other",
  });
  // A label left empty is sent as entered, for the API to refuse.
  const unnamed = { ...bare, withoutTopicLabel: " " };
  expect(choose(unnamed, "topic")).toHaveProperty(
    "scores_shown.without_topic_label",
    "",
  );
  expect(draftOf(ASSEMBLY, PROPOSED).scoresShown).toBe("section");
});

test("an item is moved within its section and to another, and past the end goes last", () => {
  const draft = draftOf(ASSEMBLY, PROPOSED);
  const within = changed(draft, {
    kind: "move item",
    item: keyOf(draft, "itm_q1"),
    to: { section: 0, item: 1 },
  });
  expect(items(within)).toEqual([["itm_q2", "itm_q1"], ["itm_q3"], ["itm_q4"]]);
  const across = changed(within, {
    kind: "move item",
    item: keyOf(draft, "itm_q1"),
    to: { section: 2, item: 9 },
  });
  expect(items(across)).toEqual([["itm_q2"], ["itm_q3"], ["itm_q4", "itm_q1"]]);
});

test("a section is added, and moved with its items", () => {
  const draft = draftOf(ASSEMBLY, PROPOSED);
  const added = changed(draft, { kind: "add section" });
  expect(items(added)).toEqual([...items(draft), []]);
  const moved = changed(draft, { kind: "move section", from: 2, to: 1 });
  expect(items(moved)).toEqual([["itm_q1", "itm_q2"], ["itm_q4"], ["itm_q3"]]);
});

test("a test without its only section has an empty one, whose place it is returned to", () => {
  const section = sectionOf(["itm_1"]);
  const before = [section];
  const draft = newDraft(PROPOSED, before);
  const removed = changed(draft, {
    kind: "remove section",
    section: section.key,
  });
  expect(items(removed)).toEqual([[]]);
  expect(changed(removed, { kind: "return section", section, before })).toEqual(
    draft,
  );
});

test("a section that is returned leaves those that hold nothing yet where they are", () => {
  const section = sectionOf(["itm_1"]);
  const before = [section, { ...sectionOf([]), rules: { may_comment: true } }];
  const draft = newDraft(PROPOSED, before);
  const removed = changed(draft, {
    kind: "remove section",
    section: section.key,
  });
  expect(changed(removed, { kind: "return section", section, before })).toEqual(
    draft,
  );
});

test("a change leaves every section it does not concern the same object", () => {
  const draft = draftOf(ASSEMBLY, PROPOSED);
  const after = changed(draft, {
    kind: "remove item",
    item: keyOf(draft, "itm_q1"),
  });
  expect(items(after)).toEqual([["itm_q2"], ["itm_q3"], ["itm_q4"]]);
  expect(after.sections[1]).toBe(draft.sections[1]);
  expect(after.sections[2]).toBe(draft.sections[2]);
});

test("each section and item is named by its place in the request", () => {
  const draft = draftOf(ASSEMBLY, PROPOSED);
  const pointers = pointersOf(draft);
  expect(draft.sections.map(({ key }) => pointers.get(key))).toEqual([
    "/parts/0/sections/0",
    "/parts/0/sections/1",
    "/parts/1/sections/0",
  ]);
  expect(pointers.get(keyOf(draft, "itm_q2"))).toBe(
    "/parts/0/sections/0/items/1",
  );
  expect(pointers.get(keyOf(draft, "itm_q4"))).toBe(
    "/parts/1/sections/0/items/0",
  );
});

/** platform/staff-interface/tests#Explanations left as they are */
test("a new test has explanations after it", () => {
  const draft = newDraft(PROPOSED, [sectionOf([])]);
  expect(assemblyOf(draft)).toHaveProperty("explanations_shown", "after_test");
});

/** platform/staff-interface/tests#Word for a pass left to each candidate */
test("a pass mark is sent as a decimal, however it is written, and with a word for a pass only where one is entered", () => {
  const draft = draftOf(ASSEMBLY, PROPOSED);
  const [first] = draft.sections;
  const passing = changed(draft, {
    kind: "section",
    section: first?.key ?? "",
    settings: { passScore: " 12,5 " },
  });
  expect(assemblyOf(passing)).toMatchObject({
    parts: [{ sections: [{ pass_score: 12.5 }, {}] }, {}],
  });
  expect(assemblyOf(passing)).not.toHaveProperty("pass_score");
  const worded = (passLabel: string) =>
    [draft, passing].map((each) =>
      assemblyOf(changed(each, { kind: "settings", settings: { passLabel } })),
    );
  for (const [unmarked, marked] of [worded(""), worded("  ")]) {
    expect(unmarked).not.toHaveProperty("pass_label");
    expect(marked).not.toHaveProperty("pass_label");
  }
  const [unmarked, marked] = worded(" Tuntas ");
  expect(unmarked).not.toHaveProperty("pass_label");
  expect(marked).toHaveProperty("pass_label", "Tuntas");
  // A pass mark of 1,200 would be one that everybody reaches as 1.2.
  const thousands = changed(draft, {
    kind: "settings",
    settings: { passScore: "1,200" },
  });
  expect(assemblyOf(thousands)).toHaveProperty("pass_score", "1,200");

  const stated = { pass_score: 25, pass_label: "Lulus" };
  expect(
    assemblyOf(draftOf({ ...ASSEMBLY, ...stated }, PROPOSED)),
  ).toMatchObject(stated);
});

test("the score of a new test is out of 100, and that of a stored one is what it states", () => {
  const bare = newDraft(PROPOSED, [sectionOf(["itm_1"])]);
  expect(assemblyOf(bare)).toHaveProperty("score_scale", "out_of_100");
  const stored = draftOf({ ...ASSEMBLY, score_scale: "out_of_100" }, PROPOSED);
  expect(assemblyOf(stored)).toHaveProperty("score_scale", "out_of_100");
});

test("a question set is sent back as it was read, and takes no item", () => {
  const set = {
    question_set: "sec_words",
    version: 2,
    qti_identifier: "W",
    pass_score: 2,
  };
  const [first, ...others] = ASSEMBLY.parts;
  const parts = [{ ...first, sections: [set, ...first.sections] }, ...others];
  const draft = draftOf(
    { ...ASSEMBLY, parts },
    PROPOSED,
    new Map([
      [
        "sec_words",
        {
          id: "sec_words",
          kind: "section",
          title: "Words of the week",
          qti_identifier: "words",
          version: 2,
          created_at: "2026-12-05T09:00:00Z",
        },
      ],
    ]),
  );
  expect(draft.sections[0]?.title).toBe("Words of the week");
  const after = changed(draft, {
    kind: "move item",
    item: keyOf(draft, "itm_q1"),
    to: { section: 0, item: 0 },
  });
  expect(after).toBe(draft);
  expect(assemblyOf(after)).toHaveProperty("parts.0.sections.0", set);
});

test("a question set takes the place of a section nothing was entered in, and of no other", () => {
  const add = (draft: Draft) =>
    assemblyOf(
      changed(draft, {
        kind: "add question set",
        set: "sec_1",
        title: "Ratios",
      }),
    );
  const bare = newDraft(PROPOSED, [sectionOf([])]);
  const set = { question_set: "sec_1" };
  expect(add(bare)).toHaveProperty("parts.0.sections", [set]);
  const timed = changed(bare, {
    kind: "section",
    section: bare.sections[0]?.key ?? "",
    settings: { timeLimit: "1" },
  });
  expect(add(timed)).toHaveProperty("parts.0.sections.1", set);
});

test("the question sets that candidates move through together have the same rules, which their test part states", () => {
  const add = (draft: Draft, set: string) =>
    changed(draft, { kind: "add question set", set, title: set });
  const both = add(
    add(newDraft(PROPOSED, [sectionOf(["itm_1"])]), "sec_1"),
    "sec_2",
  );
  const commented = changed(both, {
    kind: "section",
    section: both.sections[2]?.key ?? "",
    settings: { rules: { may_comment: true } },
  });
  expect(assemblyOf(commented)).toMatchObject({
    parts: [
      {
        rules: { may_comment: true },
        sections: [
          { rules: { may_comment: false } },
          { question_set: "sec_1" },
          { question_set: "sec_2" },
        ],
      },
    ],
  });
});

/** platform/staff-interface/tests#Question set moved past others */
test("a question set moved past others leaves them their rules, and keeps its own", () => {
  const TRIES = { tries: 3 };
  const draft = draftOf(
    {
      ...ASSEMBLY,
      explanations_shown: "after_each_item",
      parts: [["sec_1"], ["sec_2", "sec_3"], ["sec_4"]].map((sets, index) => ({
        title: `Part ${String(index)}`,
        ...(index === 0 ? { rules: TRIES } : {}),
        sections: sets.map((question_set) => ({ question_set })),
      })),
    },
    PROPOSED,
  );
  const moved = [0, 1, 2].reduce(
    (before, from) =>
      changed(before, { kind: "move section", from, to: from + 1 }),
    draft,
  );
  const { parts } = assemblyOf(moved) as Assembly;
  expect(
    parts.map(({ rules, sections }) => [
      rules,
      sections.map((each) => "question_set" in each && each.question_set),
    ]),
  ).toEqual([
    [undefined, ["sec_2"]],
    [undefined, ["sec_3", "sec_4"]],
    [TRIES, ["sec_1"]],
  ]);
});

test("a question set is sent as it was returned", () => {
  const whole: Whole<QuestionSet> = {
    title: "Ratios",
    instructions: "<p>Show your work.</p>",
    items: [{ item: "itm_1", version: 2 }],
    select: 1,
    shuffle: true,
  };
  expect(questionSetOf(sectionOfStored(whole))).toEqual(whole);
  const { title } = whole;
  expect(
    questionSetOf(sectionOfStored({ title, items: [], shuffle: false })),
  ).toEqual({ title, items: [] });
});
