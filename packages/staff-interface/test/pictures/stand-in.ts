/**
 * What the screens of the pictures are answered with: the files of the
 * build, and one organisation, whose administrator sees every screen. No
 * service runs, so each screen shows the same on any machine. The types are
 * those of the API's description, so a change of it that this does not
 * follow fails the type check.
 */
import type {
  AssembledTest,
  AuditRecord,
  CandidateRecord,
  ContentDescription,
  CorrectedContent,
  DisclosedAccessCode,
  Entry,
  EntryRecord,
  ExaminationInFull,
  ExaminationOfContent,
  GivenMark,
  Group,
  ListedContent,
  ListedExamination,
  MarkersCompared,
  MarkingProgress,
  MarksOfResponse,
  Me,
  ObservationCounts,
  ObservedEntry,
  Organization,
  PlatformCredential,
  QuestionSetVersion,
  QuestionsOfTest,
  ReferringContent,
  ReleaseCounts,
  Report,
  RescoringChange,
  ResultOfOneAttempt,
  ResultsOfEntry,
  StaffMember,
  StoredPassage,
  StoredQuestion,
  TakenResponse,
  Test,
} from "@provatia/platform-client";
import { type Answers, refusal } from "@provatia/platform-testing/stand-in";

import { NO_RESULT } from "../release-counts.ts";
import {
  CIVIL_SERVICE,
  ENGLISH_FOR_GUIDES,
  TEST_TEMPLATES,
} from "../test-templates.ts";

/** The build of the staff interface. */
const BUILD = new URL("../../dist/", import.meta.url);

/** The moment every screen is shown at: 09:20 in Jakarta. */
export const NOW = new Date("2027-01-11T02:20:00Z");

/** The file of the build at `path`, which is the page itself for a screen. */
export function fileAt(path: string): URL | undefined {
  return path.startsWith("/v1/")
    ? undefined
    : new URL(path.startsWith("/assets/") ? `.${path}` : "index.html", BUILD);
}

/** One page, the last, of a list of `data`. */
export function page<Value>(data: readonly Value[]): {
  readonly data: readonly Value[];
} {
  return { data };
}

/** An identifier of the kind `prefix`, the `number`th of the gallery. */
function identifier(prefix: string, number: number): string {
  return `${prefix}_06hzp1s9q4d4m8qz7v3d5r8${String(number).padStart(3, "0")}`;
}

/** The administrator who looks at the screens. */
export const ADMINISTRATOR: Me = {
  id: identifier("stf", 1),
  display_name: "Dewi Lestari",
  email_address: "dewi@observatorium.example",
  locale: null,
  photos_held: true,
  assignments: [],
  roles: ["administrator", "marker"],
  scopes: [
    "content:read",
    "content:write",
    "candidates:read",
    "candidates:write",
    "examinations:read",
    "examinations:write",
    "entries:write",
    "admission:write",
    "invigilation:read",
    "invigilation:write",
    "coordination:write",
    "marks:read",
    "marks:write",
    "results:read",
    "results:release",
    "results:write",
    "records:delete",
    "audit:read",
  ],
};

/** An invigilator, whom fewer screens are shown. */
export const INVIGILATOR: Me = {
  ...ADMINISTRATOR,
  roles: ["invigilator"],
  scopes: [
    "candidates:read",
    "candidates:write",
    "examinations:read",
    "examinations:write",
    "entries:write",
    "admission:write",
    "invigilation:read",
    "invigilation:write",
  ],
};

/** A marker, whom only what is to mark is shown. */
export const MARKER: Me = {
  ...ADMINISTRATOR,
  roles: ["marker"],
  scopes: ["marks:write"],
};

/** The candidates, one with a name that needs two lines. */
const NAMES = [
  "Ani Wulandari",
  "Budi Santoso",
  "Citra Kusumawardhani Suryaningrat Hadiwinoto",
  "Dian Permata",
  "Eka Prasetya",
] as const;

/** The reference of the candidate at `index`. */
function referenceOf(index: number): string {
  return `2027-00${String(41 + index)}`;
}

/** Their records. */
export const RECORDS: readonly CandidateRecord[] = NAMES.map((name, index) => ({
  id: identifier("cdr", index),
  candidate: identifier("cnd", index),
  name,
  reference: referenceOf(index),
  has_photo: false,
  pnp_document: null,
  access_needs: {
    breaks: false,
    interface_languages: [],
    active: [],
    offered: [],
  },
  other_needs: { stated: [], prohibited: [] },
  created_at: "2026-12-01T02:00:00Z",
}));

/** The groups, one with a name that needs two lines. */
export const GROUPS: readonly Group[] = [
  "Year 12 A",
  "Year 12 B",
  "Selection of the national team for the astronomy olympiad",
].map((name, index) => ({
  id: identifier("grp", index),
  name,
  created_at: "2026-12-01T02:00:00Z",
}));

/** The test the examinations are of. */
export const TEST: Test = {
  id: identifier("tst", 1),
  title: "Physics",
  version: 3,
  parts: [
    {
      identifier: "mechanics",
      title: "Mechanics",
      sections: [{ identifier: "motion", title: "Motion" }],
    },
    {
      identifier: "optics",
      title: "Optics",
      sections: [{ identifier: "light", title: "Light" }],
    },
  ],
  maximum_seconds: 5_400,
  timed_units: [],
  outcomes: [
    {
      identifier: "SCORE",
      label: "Total score",
      cardinality: "single",
      base_type: "float",
      maximum: 100,
    },
    {
      identifier: "MECHANICS",
      label: "Mechanics",
      cardinality: "single",
      base_type: "float",
      maximum: 60,
    },
    {
      identifier: "PASSED",
      label: "Passed",
      cardinality: "single",
      base_type: "boolean",
    },
  ],
  candidate_needs: {
    scores: [
      {
        identifier: "FIRST_STAGE",
        label: "First stage",
        number_type: "float",
        minimum: 0,
        maximum: 550,
      },
    ],
    parts: [
      {
        identifier: "ESSAY",
        title: "Essay in English",
        variable: "CHOSEN_PARTS",
      },
    ],
  },
  device_check: "none",
  shows_solutions: true,
  draws_items: false,
  created_at: "2026-12-14T02:10:00Z",
  created_by: "Rina Halim",
};

/** The examination that is open, with two rooms. */
export const OPEN: ExaminationInFull = {
  id: identifier("exm", 1),
  title: "Physics, first sitting",
  test: TEST.id,
  test_title: TEST.title,
  candidate_needs: TEST.candidate_needs,
  test_version: 3,
  state: "published",
  created_at: "2026-12-01T02:00:00Z",
  opens_at: "2027-01-11T02:00:00Z",
  closes_at: "2027-01-11T04:00:00Z",
  attempt_limit: 1,
  offered_needs: [],
  other_offered: [],
  candidates_read: "score",
  admitted_by: "invigilator",
  device_check: "none",
  end_waits_for_answers: false,
  time_warning_minutes: 5,
  results_released: "by_staff",
  candidates_may_cancel: false,
  score_board: false,
  score_reports: true,
  marker_comments_shown: false,
  safe_exam_browser: false,
  start_code_minutes: 15,
  marking: { markers: 1 },
  replacements: [],
  entries: 5,
  covers_every_entry: true,
  entries_not_taken: 0,
  codes_used: true,
  entries_waiting: 2,
  rooms: [
    { name: "Lab 2", entries: 3, without_attempt: 2 },
    {
      name: "Lab 3",
      opens_at: "2027-01-11T03:00:00Z",
      closes_at: "2027-01-11T03:30:00Z",
      entries: 1,
      without_attempt: 1,
    },
  ],
  without_room: { entries: 1, without_attempt: 1 },
  maximum_seconds: 5_400,
  longer_times: [{ room: "Lab 3", maximum_seconds: 8_100 }],
};

/** One that is not published, and shares questions with another. */
export const DRAFT: ExaminationInFull = {
  ...OPEN,
  id: identifier("exm", 2),
  title: "Physics, second sitting",
  state: "draft",
  opens_at: "2027-01-12T02:00:00Z",
  closes_at: "2027-01-12T04:00:00Z",
  codes_used: false,
  entries_waiting: 0,
  rooms: [],
  without_room: { entries: 5, without_attempt: 5 },
  latest_test_version: OPEN.test_version,
  shared_items: [
    {
      examination: OPEN.id,
      title: OPEN.title,
      opens_at: OPEN.opens_at,
      same_test: false,
      items: 2,
      titles: ["Pendulum", "Free fall"],
      annulled: 1,
      annulled_titles: ["Pendulum"],
    },
  ],
  superseded_content: [
    {
      id: identifier("itm", 1),
      kind: "item",
      title: "Free fall",
      version: 1,
      latest_version: 2,
    },
    {
      id: identifier("stm", 1),
      kind: "stimulus",
      title: "The rivers of Mars",
      version: 1,
      latest_version: 2,
    },
  ],
};

/** One that is closed, whose results are to be released. */
export const CLOSED: ExaminationInFull = {
  ...OPEN,
  id: identifier("exm", 3),
  title: "Chemistry, final",
  state: "closed",
  opens_at: "2027-01-08T02:00:00Z",
  closes_at: "2027-01-08T04:00:00Z",
  deletes_at: "2028-01-08T04:00:00Z",
  entries_not_taken: 1,
  entries_waiting: 0,
  responses_to_mark: 0,
  entries_unreleased: 4,
  entries_not_final: 1,
};

/** One whose candidates enter alone, open for months. */
export const PRACTICE: ExaminationInFull = {
  ...OPEN,
  id: identifier("exm", 4),
  title: "Practice test",
  admitted_by: "automatic",
  results_released: "at_completion",
  opens_at: "2026-11-01T02:00:00Z",
  closes_at: "2027-05-31T10:00:00Z",
  entries_waiting: 0,
  rooms: [],
  without_room: { entries: 5, without_attempt: 5 },
};

/** Every examination. */
const EXAMINATIONS = [OPEN, DRAFT, CLOSED, PRACTICE];

/** The examinations in the state the address asks for. */
function listed(address: URL): object {
  const query = address.searchParams;
  return page<ListedExamination>(
    query.get("awaiting") === "false"
      ? []
      : EXAMINATIONS.filter(
          ({ state }) => (query.get("state") ?? state) === state,
        ),
  );
}

/**
 * The staff members, one of whom has not set up their sign-in, and one of
 * whom left and has no name any more.
 */
export const MEMBERS: readonly StaffMember[] = [
  {
    id: ADMINISTRATOR.id,
    display_name: ADMINISTRATOR.display_name,
    email_address: ADMINISTRATOR.email_address,
    active: true,
    enrolled: true,
    roles: ["administrator", "marker"],
    assignments: [],
    created_at: "2026-11-01T02:00:00Z",
    sign_in_link: null,
  },
  {
    id: identifier("stf", 2),
    display_name: "Fajar Nugroho",
    email_address: "fajar@observatorium.example",
    active: true,
    enrolled: true,
    roles: ["invigilator"],
    assignments: [{ examination: OPEN.id, room: "Lab 2" }],
    created_at: "2026-11-01T02:00:00Z",
    sign_in_link: null,
  },
  {
    id: identifier("stf", 3),
    display_name: "Gita Maharani",
    email_address: "gita@observatorium.example",
    active: true,
    enrolled: false,
    roles: ["author", "coordinator"],
    assignments: [],
    created_at: "2027-01-10T02:00:00Z",
    sign_in_link: { kind: "invitation", expires_at: "2027-01-17T02:00:00Z" },
  },
  {
    id: identifier("stf", 4),
    display_name: null,
    email_address: null,
    active: false,
    enrolled: false,
    roles: ["marker"],
    assignments: [],
    created_at: "2026-11-01T02:00:00Z",
    sign_in_link: null,
  },
];

/** The item `title`, number `index` of the item bank, `about` it the rest. */
function itemOf(
  title: string,
  index: number,
  about: Pick<ListedContent, "question_kinds" | "topic"> &
    Partial<Pick<ListedContent, "points" | "version">>,
): ListedContent {
  return {
    id: identifier("itm", index),
    kind: "item",
    title,
    qti_identifier: title.toLowerCase().replaceAll(" ", "-"),
    version: 1,
    points: 1,
    answer_points: [{ least: 0, most: about.points ?? 1 }],
    created_at: "2026-12-01T02:00:00Z",
    ...about,
  };
}

/** The item whose screen is shown. */
export const ITEM = itemOf("Period of a pendulum", 0, {
  question_kinds: ["choice"],
  topic: "Mechanics",
});

/** The content of the item bank. */
export const CONTENT: readonly ListedContent[] = [
  {
    id: TEST.id,
    kind: "test",
    title: TEST.title,
    qti_identifier: "physics",
    version: 3,
    created_at: "2026-12-01T02:00:00Z",
  },
  ITEM,
  itemOf("Free fall", 1, {
    question_kinds: ["typed"],
    topic: "Mechanics",
    version: 2,
  }),
  itemOf("Why the sky is blue", 2, { question_kinds: ["essay"], points: 9 }),
];

/** A question set that two tests hold. */
export const QUESTION_SET: ListedContent = {
  id: identifier("sec", 1),
  kind: "section",
  title: "Motion",
  qti_identifier: "motion",
  version: 2,
  created_at: "2026-12-01T02:00:00Z",
};

/** What the question set is made of. */
const STORED_SET: QuestionSetVersion = {
  id: QUESTION_SET.id,
  qti_identifier: QUESTION_SET.qti_identifier,
  version: 2,
  question_set: {
    title: QUESTION_SET.title,
    instructions: "<p>Give your answers to two decimals.</p>",
    items: CONTENT.slice(1).map(({ id }) => ({ item: id })),
    select: 2,
    shuffle: true,
  },
};

/** The question of {@link ITEM}, as it is changed. */
export const QUESTION: StoredQuestion = {
  id: ITEM.id,
  version: 1,
  root: identifier("root", 1),
  path: "items/pendulum.xml",
  question: {
    kind: "one_answer",
    language: "en",
    title: ITEM.title,
    text: "<p>A pendulum is made four times as long. How does its period change?</p>",
    options: [
      { id: "A", text: "It stays the same" },
      { id: "B", text: "It doubles" },
      { id: "C", text: "It becomes four times as long" },
    ],
    right: "B",
    points: 1,
    explanation:
      "<p>The period grows with the <strong>square root</strong> of the length.</p>",
  },
};

/** A file of this directory, or of the packages of the repository. */
const FILES = {
  pendulum: new URL("./files/pendulum.xml", import.meta.url),
  links: new URL("./files/invitation-links.csv", import.meta.url),
  mars: new URL("../../../../content/planets/images/mars.png", import.meta.url),
  tone: new URL(
    "../../../../conformance/fixtures/rendering/catalog/transcript/tone.wav",
    import.meta.url,
  ),
};

/** The test, as what it holds is said to be held by it. */
const TESTED: ReferringContent = {
  id: TEST.id,
  kind: "test",
  title: TEST.title,
  version: 3,
  referenced_versions: [1],
  examinations: 2,
};

/** What holds the question. */
const REFERENCES: readonly ReferringContent[] = [TESTED];

/** The answers of storing the picture of Mars. */
export const PICTURE_STORED: Answers = {
  "POST /v1/question-files": {
    root: identifier("root", 2),
    path: "file-1.png",
  },
  [`GET /v1/question-files/${identifier("root", 2)}/file-1.png`]: FILES.mars,
};

/** The answer of an import of three staff members. */
export const STAFF_IMPORTED: Answers = {
  "POST /v1/staff-members/import": FILES.links,
};

/** The answer of reading the sound `pendulum.wav` of the question. */
export const SOUND_READ: Answers = {
  [`GET /v1/question-files/${QUESTION.root}/items/pendulum.wav`]: FILES.tone,
};

/** A passage that two questions are about. */
export const PASSAGE: ListedContent = {
  id: identifier("stm", 1),
  kind: "stimulus",
  title: "The rivers of Mars",
  qti_identifier: "rivers",
  version: 1,
  created_at: "2026-12-01T02:00:00Z",
};

/** The passage, as it is changed. */
const STORED_PASSAGE: StoredPassage = {
  id: PASSAGE.id,
  version: 1,
  root: identifier("root", 3),
  path: "rivers.xml",
  passage: {
    title: PASSAGE.title,
    language: "en",
    text: "<p>Mars is dry today, but its surface keeps the marks of water. Long valleys branch as rivers do, and some end in fans of sand and clay that only a lake could have left.</p><p>In 2021 a rover landed beside one such fan. The rounded stones it photographed had been carried and worn by a current strong enough to roll them.</p>",
  },
};

/** What the version of the test holds. */
const DESCRIPTION: ContentDescription = {
  title: TEST.title,
  unmatched_keys: [],
  companion_materials: [],
  question_kinds: [],
  declares_context: false,
  vendor_extensions: [],
  outcomes: [{ identifier: "SCORE", minimum: 0, maximum: 100 }],
  structure: {
    time_limits: { maximum_seconds: 5400 },
    parts: TEST.parts.map(({ identifier: part, title, sections }) => ({
      identifier: part,
      title,
      navigation_mode: "nonlinear",
      submission_mode: "individual",
      time_limits: {},
      questions: 2 * sections.length,
      questions_given: 2 * sections.length,
      sections: sections.map((section) => ({
        identifier: section.identifier,
        title: section.title,
        depth: 0,
        questions: 2,
        questions_given: 2,
        time_limits: {},
      })),
    })),
  },
};

/** What the item asks. */
export const ITEM_DESCRIPTION: ContentDescription = {
  title: ITEM.title,
  unmatched_keys: [],
  companion_materials: [],
  question_kinds: ["choice"],
  declares_context: false,
  vendor_extensions: [],
  outcomes: [{ identifier: "SCORE", minimum: 0, maximum: 1 }],
};

/** The assembly of the test. */
export const ASSEMBLY: AssembledTest = {
  id: TEST.id,
  qti_identifier: "physics",
  version: 3,
  assembly: {
    title: TEST.title,
    navigation_mode: "nonlinear",
    explanations_shown: "after_test",
    time_limit_seconds: 5400,
    score_scale: "out_of_100",
    pass_score: 60,
    pass_label: "Passed",
    scores_shown: {
      total_label: "Total",
      each: "topic",
      without_topic_label: "Other",
    },
    parts: [
      {
        title: "Mechanics",
        sections: [
          {
            title: "Motion",
            shuffle: false,
            items: CONTENT.slice(1).map(({ id }) => ({ item: id })),
          },
        ],
      },
    ],
  },
};

/** A question of the topic of {@link ITEM} that the test does not hold. */
export const REPLACEMENT = itemOf("Swing of a clock", 3, {
  question_kinds: ["choice"],
  topic: "Mechanics",
});

/** Another, which gives 2 points. */
export const UNLIKE = itemOf("Two pendulums compared", 4, {
  question_kinds: ["statements"],
  topic: "Mechanics",
  points: 2,
});

/** The questions of the test in their places, where it was imported. */
const HELD: QuestionsOfTest = {
  version: 3,
  superseded_content: [],
  parts: TEST.parts.map(({ identifier: part, title, sections }, index) => ({
    identifier: part,
    title,
    sections: sections.map((section) => ({
      identifier: section.identifier,
      title: section.title,
      questions: (index === 0
        ? CONTENT.slice(1, 3)
        : [
            ...CONTENT.slice(3),
            itemOf("Colours of a sunset", 20, { question_kinds: ["essay"] }),
          ]
      ).map(({ id, title: asked, question_kinds: kinds = [] }, place) => ({
        place: `${section.identifier}-${String(place)}`,
        item: id,
        version: 1,
        title: asked,
        question_kinds: kinds,
        ...(index === 0
          ? { points: 1, answer_points: [{ least: 0, most: 1 }] }
          : {}),
        exchangeable: true,
      })),
    })),
  })),
};

/** The list of `content`, by the identifiers, the kind, and the topic asked. */
function foundIn(content: readonly ListedContent[]) {
  return ({ searchParams: sought }: URL) =>
    page(
      content.filter(
        ({ id, kind, topic }) =>
          (sought.get("ids")?.split(",") ?? [id]).includes(id) &&
          kind === (sought.get("kind") ?? kind) &&
          topic === (sought.get("topic") ?? topic),
      ),
    );
}

/** An examination whose test holds the question, or the passage, at version 1. */
function examinationOfQuestion(
  { id, title, state, opens_at }: ExaminationInFull,
  counts: Pick<ExaminationOfContent, "started" | "released">,
): ExaminationOfContent {
  return {
    id,
    title,
    state,
    opens_at,
    versions: [1],
    annulled: false,
    ...counts,
  };
}

/** The examinations that hold either, the latest published first. */
const HOLDING: readonly ExaminationOfContent[] = [
  examinationOfQuestion(OPEN, { started: 0, released: 0 }),
  examinationOfQuestion(CLOSED, { started: 1240, released: 1236 }),
];

/** What is answered of the question once its version 2 is stored. */
export const QUESTION_CORRECTED: Answers = {
  [`GET /v1/content/${ITEM.id}`]: { ...ITEM, version: 2 },
  [`GET /v1/content/${ITEM.id}/references`]: page([
    {
      id: QUESTION_SET.id,
      kind: "section",
      title: QUESTION_SET.title,
      version: QUESTION_SET.version,
      referenced_versions: [1],
    },
    { ...TESTED, title: "Physics, resit" },
    {
      ...TESTED,
      id: identifier("tst", 2),
      title: "Motion in a straight line",
      through: [
        {
          id: QUESTION_SET.id,
          title: QUESTION_SET.title,
          referenced_versions: [1],
        },
      ],
    },
  ] satisfies readonly ReferringContent[]),
};

const PASSAGE_DESCRIPTION = {
  ...ITEM_DESCRIPTION,
  title: PASSAGE.title,
  question_kinds: [],
  outcomes: [],
};

/** What is answered of the passage once its version 2 is stored. */
export const PASSAGE_CORRECTED: Answers = {
  [`GET /v1/content/${PASSAGE.id}`]: { ...PASSAGE, version: 2 },
  [`GET /v1/content/${PASSAGE.id}/versions/2/description`]: PASSAGE_DESCRIPTION,
};

/** What is answered of the test where it was imported and not assembled. */
export const IMPORTED: Answers = {
  [`GET /v1/tests/${TEST.id}/assembly`]: refusal(409, "test_not_assembled"),
  [`GET /v1/tests/${TEST.id}/questions`]: HELD,
  "GET /v1/content": foundIn([...CONTENT.slice(1, 3), REPLACEMENT, UNLIKE]),
};

/** The same, where the test uses a file of its package. */
export const NOT_EXCHANGEABLE: Answers = {
  ...IMPORTED,
  [`GET /v1/tests/${TEST.id}/questions`]: refusal(
    409,
    "questions_not_exchangeable",
  ),
};

/** The entries of an examination, as `state` gives each. */
const ENTRIES: readonly Entry[] = RECORDS.map(
  ({ id, name, reference }, index) => ({
    id: identifier("ent", index),
    candidate_record: id,
    name,
    reference,
    room: index < 3 ? "Lab 2" : "Lab 3",
    // The fourth has no score yet, and the fifth goes without one.
    ...(index === 3
      ? {}
      : { outcomes: { FIRST_STAGE: index === 4 ? null : 350 + index * 24 } }),
    ...(index % 2 === 0
      ? {}
      : {
          context_values: { CHOSEN_PARTS: { list: { identifier: ["ESSAY"] } } },
        }),
    state: (["waiting", "waiting", "admitted", "completed", "absent"] as const)[
      index
    ] as Entry["state"],
    attempt_count: index === 2 || index === 3 ? 1 : 0,
    attempt_open: index === 2,
    created_at: "2026-12-01T02:00:00Z",
  }),
);

/** What lists those of `entries` in the state the address asks for. */
export function listing(entries: readonly Entry[]): (address: URL) => object {
  return (address) => {
    const asked = address.searchParams.get("state");
    return page<Entry>(
      entries.filter(({ state }) => (asked ?? state) === state),
    );
  };
}

/** Three of them who did not take it, the last of whom waited in vain. */
export const ABSENT: readonly Entry[] = ENTRIES.slice(0, 3).map(
  (entry, index) => ({
    ...entry,
    state: index === 2 ? "refused" : "absent",
    attempt_count: 0,
    attempt_open: false,
  }),
);

/** The identifier of the entry `index` of those added to an examination. */
const addedId = (index: number) => identifier("ent", index + 10);

/**
 * The entry `held` as it is added to another examination, with its code: the
 * answer names no candidate.
 */
export function addedAnew(held: Entry | undefined, index: number): object {
  return {
    ...held,
    id: addedId(index),
    name: undefined,
    reference: undefined,
    room: null,
    entry_number: index + 1,
    access_code: `Q3WD8HPA6NC${String(index)}`,
    entry_url: `https://platform.example/candidate/#Q3WD8HPA6NC${String(index)}`,
    has_photo: false,
  };
}

/** The attempt whose result is shown. */
const ATTEMPT = identifier("att", 3);

/** The entries as the invigilation screen follows them. */
const OBSERVED: readonly ObservedEntry[] = ENTRIES.map(
  ({ id, candidate_record, name, reference, room, state }, index) => ({
    id,
    candidate_record,
    ...(name === undefined ? {} : { name }),
    ...(reference === undefined ? {} : { reference }),
    room,
    state,
    ...(state === "waiting"
      ? { waiting_began_at: "2027-01-11T02:14:00Z", has_photo: false }
      : {}),
    ...(index === 2
      ? {
          attempt: {
            id: identifier("att", index),
            state: "in_progress",
            break_held: false,
            cut_short: false,
            items_presented: 12,
            items_responded: 7,
            remaining_times: [{ identifier: "physics", seconds: 4210 }],
            seconds_left: 4210,
          },
        }
      : {}),
  }),
);

/**
 * The entries that stand where the address asks for them: each does where its
 * state says, but for the one who writes. Without a standing it is all of them.
 */
function observed({ searchParams: sought }: URL): object {
  const standing = sought.get("standing");
  return page(
    standing === null
      ? OBSERVED
      : OBSERVED.filter(
          ({ state, attempt }) =>
            standing === (attempt === undefined ? state : "writing"),
        ),
  );
}

/**
 * The entries whose test is open as the address asks for them by where they
 * stand: two are paused, and one goes on.
 */
export function underWay({ searchParams: sought }: URL): object {
  const [, , writing] = OBSERVED;
  return page(
    OBSERVED.slice(0, 3).flatMap((entry, index) => {
      const isPaused = index < 2;
      return sought.get("standing") === (isPaused ? "suspended" : "writing")
        ? [
            {
              ...entry,
              state: "admitted",
              attempt: {
                ...writing?.attempt,
                state: isPaused ? "suspended" : "in_progress",
                ...(isPaused
                  ? {
                      suspended_by: {
                        actor: MEMBERS[1]?.id ?? "",
                        asked_at: "2027-01-11T02:12:00Z",
                        extent: "room",
                      },
                    }
                  : {}),
              },
            },
          ]
        : [];
    }),
  );
}

/** How many entries stand where. */
const COUNTS: ObservationCounts = {
  waiting: 2,
  waiting_to_go_on: 0,
  writing: 1,
  suspended: 0,
  on_break: 0,
  cut_off: 0,
  awaiting_engine: 0,
  not_started: 1,
  completed: 1,
  may_start_again: 0,
  may_cancel_result: 0,
  absent: 0,
  still_to_come: 0,
  refused: 0,
  withdrawn: 0,
  examination_suspended: false,
  timed_units: ["physics"],
  longest_remaining_seconds: 4210,
  cut_short: 0,
};

/** What happened to an entry. */
const RECORD: EntryRecord = {
  entry: ENTRIES[2]?.id ?? "",
  happenings: [
    {
      type: "entry.waiting",
      actor: "candidate",
      occurred_at: "2027-01-11T02:01:00Z",
    },
    {
      type: "entry.admitted",
      actor: MEMBERS[1]?.id ?? "",
      occurred_at: "2027-01-11T02:03:00Z",
    },
    {
      type: "item_viewed",
      number: 1,
      actor: "candidate",
      occurred_at: "2027-01-11T02:04:00Z",
    },
  ],
};

/** The report of a closed examination, signed once. */
const REPORT: Report = {
  examination: CLOSED.id,
  title: CLOSED.title,
  attendance: ENTRIES.map(({ id, name = "", reference = "", room }, index) => ({
    entry: id,
    name,
    reference,
    room,
    number: index + 1,
    state: index === 4 ? "absent" : "completed",
    attempts:
      index === 4
        ? []
        : [
            {
              attempt: identifier("att", index),
              started_at: "2027-01-08T02:05:00Z",
              completed_at: "2027-01-08T03:31:00Z",
            },
          ],
  })),
  happenings: [
    ...ENTRIES.slice(0, 4).map(({ id }, index) => ({
      type: "attempt.suspended",
      actor: MEMBERS[1]?.id ?? "",
      entry: id,
      occurred_at: `2027-01-08T02:41:0${String(index)}Z`,
    })),
    {
      type: "attempt.time_granted",
      actor: MEMBERS[1]?.id ?? "",
      entry: ENTRIES[1]?.id ?? "",
      seconds: 300,
      occurred_at: "2027-01-08T03:02:00Z",
    },
  ],
  staff: [{ id: MEMBERS[1]?.id ?? "", name: "Fajar Nugroho" }],
  signatures: [
    {
      staff_member: MEMBERS[1]?.id ?? "",
      name: "Fajar Nugroho",
      signed_at: "2027-01-08T04:10:00Z",
      current: true,
    },
  ],
};

/** The report of the room `room` alone, which nobody has signed, or whole. */
function reportIn(room: string | null): Report {
  if (room === null) {
    return REPORT;
  }
  const attendance = REPORT.attendance.filter(
    (attended) => attended.room === room,
  );
  return {
    ...REPORT,
    room,
    attendance,
    happenings: REPORT.happenings.filter(({ entry }) =>
      attendance.some((attended) => attended.entry === entry),
    ),
    signatures: [],
  };
}

/** The outcomes of a result of `score` points. */
function outcomes(score: number): ResultOfOneAttempt["outcomes"] {
  return [
    { identifier: "SCORE", value: { base: { float: score } }, maximum: 100 },
  ];
}

/** The results of the entries, one of which awaits a score. */
export const RESULTS: readonly ResultsOfEntry[] = ENTRIES.slice(0, 4).map(
  ({ id, name = "", reference = "" }, index) => ({
    entry: id,
    name,
    reference,
    reports: [],
    withdrawn: false,
    attempts: [
      {
        attempt: identifier("att", index),
        number: 1,
        status: index === 3 ? "awaiting_outcome" : "final",
        started_at: "2027-01-08T02:05:00Z",
        completed_at: "2027-01-08T03:31:00Z",
        outcomes: outcomes(91 - 7 * index),
        sections_cut_short: index === 1 ? ["light"] : [],
        terminated: index === 2,
        not_rescored: false,
      },
    ],
  }),
);

/** What the last rescoring changed: who gained a place, and who lost one. */
const CHANGES: readonly RescoringChange[] = RESULTS.slice(0, 3).map(
  ({ entry, name, reference, attempts }, index) => ({
    entry,
    name,
    reference,
    attempt: attempts[0]?.attempt ?? "",
    cancelled: false,
    scores: [
      {
        identifier: "SCORE",
        before: { base: { float: 91 - 7 * index - (index === 0 ? 5 : 0) } },
        after: { base: { float: 91 - 7 * index } },
      },
    ],
    rank: { before: [22, 14, 9][index] ?? 1, after: [12, 15, 11][index] ?? 1 },
    changed_since: index === 1,
  }),
);

/** What a release would release. */
export const RELEASE: ReleaseCounts = {
  ...NO_RESULT,
  not_final: 1,
  releasable: 3,
  releasable_entries: ENTRIES.slice(0, 3).map(({ id }) => id),
  results: 5,
  corrected_content: [
    {
      id: ITEM.id,
      kind: "item",
      title: ITEM.title,
      annulled: true,
      restored: false,
      was_replaced: false,
    },
  ],
};

/** The same, where a colleague holds one of them back. */
export const ONE_HELD: ReleaseCounts = {
  ...RELEASE,
  releasable: 2,
  releasable_entries: RELEASE.releasable_entries.slice(1),
  held: 1,
  held_entries: RELEASE.releasable_entries.slice(0, 1),
};

/** The same, where most candidates chose another option than the key names. */
export const KEYS_TO_CHECK: ReleaseCounts = {
  ...RELEASE,
  results: 40,
  keys_unchecked: [{ reason: "scored_elsewhere", questions: 1 }],
  keys_to_check: [
    {
      number: 2,
      opened: 40,
      right: 2,
      key_doubted: true,
      corrected: false,
      question: {
        item: ITEM.id,
        version: 1,
        title: ITEM.title,
        key: { label: "B", chosen: 2 },
        most_chosen_wrong: { label: "C", chosen: 30 },
      },
    },
    {
      number: 14,
      opened: 38,
      right: 12,
      key_doubted: false,
      corrected: false,
      question: { item: identifier("itm", 1), version: 1, title: "Free fall" },
    },
  ],
};

/** A response that a marker has taken. */
const RESPONSE = identifier("rsp", 1);

/** Its marks. */
const MARKS: MarksOfResponse = {
  response: RESPONSE,
  examination: CLOSED.id,
  state: "settled",
  marks: [
    {
      id: identifier("mrk", 1),
      marked_by: ADMINISTRATOR.id,
      marked_at: "2027-01-09T02:00:00Z",
      values: { SCORE: 3 },
      ranges: { SCORE: { minimum: 0, maximum: 5 } },
      comment: "It names scattering, and not its cause.",
    },
  ],
  corrections: [],
};

/** The essay's markup, as the kernel gives it to a marker. */
const ESSAY = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="sky" title="Why the sky is blue" time-dependent="false">
  <qti-response-declaration identifier="ESSAY" cardinality="single" base-type="string"/>
  <qti-item-body>
    <qti-extended-text-interaction response-identifier="ESSAY" data-least-words="50" data-greatest-words="100">
      <qti-prompt>Why is the sky blue?</qti-prompt>
    </qti-extended-text-interaction>
    <qti-rubric-block use="scoring" view="scorer"><qti-content-body><p>Give 5 for scattering that grows as the wavelength shrinks, 3 for scattering alone, and 0 otherwise.</p></qti-content-body></qti-rubric-block>
  </qti-item-body>
</qti-assessment-item>`;

/** What was answered to it. */
const RESPONSES = {
  ESSAY: { base: { string: "The air scatters blue light more than red." } },
};

/** The mark that the marker gave last. */
const LAST_MARK: GivenMark = {
  response: identifier("rsp", 2),
  item: "sky",
  number: 12,
  title: "Why the sky is blue",
  values: { SCORE: 3 },
  marked_at: "2027-01-11T02:18:00Z",
};

/** Those the marker gave, the last first. */
const OWN_MARKS: readonly GivenMark[] = [
  LAST_MARK,
  {
    ...LAST_MARK,
    response: identifier("rsp", 1),
    values: { SCORE: 5 },
    marked_at: "2027-01-10T09:36:00Z",
  },
];

/** The response taken. */
export const TAKEN: TakenResponse = {
  id: RESPONSE,
  examination_title: CLOSED.title,
  title: "Why the sky is blue",
  number: 12,
  kernel_url: "https://kernel.gallery.invalid/",
  markup: ESSAY,
  stimuli: [],
  responses: RESPONSES,
  outcomes: [
    { identifier: "SCORE", base_type: "float", minimum: 0, maximum: 5 },
  ],
  comment_shown: false,
  stands_at_once: false,
  reservation_ends_at: "2027-01-11T02:50:00Z",
  last_mark: LAST_MARK,
};

/** The result of one attempt, which is final. */
export const RESULT: ResultOfOneAttempt = {
  attempt: ATTEMPT,
  examination: CLOSED.id,
  examination_title: CLOSED.title,
  test_title: TEST.title,
  test_version: TEST.version,
  entry: ENTRIES[3]?.id ?? "",
  name: NAMES[3],
  reference: referenceOf(3),
  attempts: [{ attempt: ATTEMPT, number: 1, ranked: false }],
  completed_at: "2027-01-08T03:31:00Z",
  terminated: false,
  withdrawn: false,
  withdrawals: [],
  terminations: [],
  status: "final",
  cancellable: false,
  candidate_outcomes: outcomes(70),
  outcomes: outcomes(70),
  sections_cut_short: [],
  engine_outcomes: [],
  revisions: [
    {
      number: 1,
      kind: "completion",
      revised_at: "2027-01-08T03:31:00Z",
      given: [],
      changed: [],
      annulled: [],
      rescorings: [],
    },
  ],
  items: [
    {
      item: CONTENT[1]?.id ?? "",
      key: "I10",
      number: 10,
      title: "Planets",
      version: 1,
      opened: true,
      duration: 41,
      maximum: 5,
      correct: false,
      annulled: false,
      chosen_labels: ["B"],
      correct_labels: ["C"],
      correct_responses: { RESPONSE: { base: { identifier: "Mars" } } },
      outcomes: { SCORE: { base: { float: 0 } } },
      responses: { RESPONSE: { base: { identifier: "Venus" } } },
    },
    {
      item: CONTENT[2]?.id ?? "",
      key: "I11",
      number: 11,
      title: "Free fall",
      version: 2,
      opened: false,
      duration: 0,
      maximum: 5,
      correct: false,
      annulled: false,
      outcomes: {},
    },
    {
      item: CONTENT[3]?.id ?? "",
      key: "I12",
      number: 12,
      title: TAKEN.title,
      version: 1,
      opened: true,
      duration: 184,
      maximum: 5,
      annulled: false,
      outcomes: { SCORE: { base: { float: 3 } } },
      responses: RESPONSES,
      response: RESPONSE,
      marks: MARKS,
    },
  ],
};

/** What is left to mark. */
const PROGRESS: MarkingProgress = {
  title: CLOSED.title,
  items: [
    {
      item: "sky",
      title: "Why the sky is blue",
      number: 12,
      responses: {
        awaiting_first_mark: 14,
        awaiting_second_mark: 0,
        awaiting_adjudication: 1,
        awaiting_others: 0,
        marked: 25,
      },
    },
  ],
};

/** The markers of its essay beside each other. */
const COMPARED: MarkersCompared = {
  markers_of_each: 1,
  items: [
    {
      item: "sky",
      title: "Why the sky is blue",
      number: 12,
      means: { SCORE: 3.8 },
      markers: [
        {
          marker: identifier("stf", 1),
          marks: 23,
          decided: 0,
          returned: 0,
          means: { SCORE: 3.846 },
        },
        {
          marker: identifier("stf", 2),
          marks: 2,
          decided: 0,
          returned: 4,
          means: {},
        },
      ],
    },
  ],
};

/** The access codes of the entries. */
export const CODES: readonly DisclosedAccessCode[] = ENTRIES.map(
  ({ id, name = "", reference = "", room }, index) => ({
    entry: id,
    name,
    reference,
    room,
    groups: GROUPS.slice(index % 2, (index % 2) + 1).map((group) => group.name),
    access_code: `7K3M9QX2T4H${String(index)}`,
    entry_url: `https://platform.example/candidate/#7K3M9QX2T4H${String(index)}`,
    has_photo: false,
    attempt_open: false,
  }),
);

/** The credentials, one of which is revoked. */
const CREDENTIALS: readonly PlatformCredential[] = [
  {
    id: identifier("plc", 1),
    name: "School administration",
    scopes: ["candidates:read", "candidates:write"],
    created_at: "2026-12-01T02:00:00Z",
    expires_at: "2027-06-01T02:00:00Z",
    revoked_at: null,
  },
  {
    id: identifier("plc", 2),
    name: "Data warehouse",
    scopes: ["results:read"],
    created_at: "2026-12-01T02:00:00Z",
    expires_at: null,
    revoked_at: "2027-01-05T02:00:00Z",
  },
];

/** A program that marks, and staff who do beside {@link MEMBERS}. */
export const MARKERS = {
  program: {
    id: identifier("plc", 3),
    name: "Essay scorer",
    scopes: ["marks:write"],
    created_at: "2026-12-01T02:00:00Z",
    expires_at: null,
    revoked_at: null,
  } satisfies PlatformCredential,
  staff: ["Dewi Kartika", "Rani Hapsari", "Yusuf Pratama"].map(
    (name, index): StaffMember => ({
      id: identifier("stf", 5 + index),
      display_name: name,
      email_address: `${name.split(" ")[0]?.toLowerCase() ?? ""}@observatorium.example`,
      active: name !== "Yusuf Pratama",
      enrolled: true,
      roles: ["marker"],
      assignments: [],
      created_at: "2026-11-01T02:00:00Z",
      sign_in_link: null,
    }),
  ),
};

/** What staff did. */
const AUDITED: readonly AuditRecord[] = (
  [
    ["examination.update", OPEN.id],
    ["examination.publish", OPEN.id],
    ["group.update", GROUPS[0]?.id],
    ["staff.change_email_address", MEMBERS[1]?.id],
  ] as const
).map(([action, resource = ""], index) => ({
  id: identifier("adr", index),
  action,
  resource,
  actor: ADMINISTRATOR.id,
  recorded_at: `2027-01-11T01:${String(50 - index * 7)}:00Z`,
  ...(action === "examination.update"
    ? {
        changes: [
          {
            field: "/ends_at",
            before: "2027-01-11T03:00:00Z",
            after: "2027-01-11T03:30:00Z",
          },
          { field: "/title" },
        ],
      }
    : {}),
}));

/** The addresses of each of `resources`, answered with it. */
function each(
  path: string,
  resources: readonly { readonly id: string }[],
): Answers {
  return Object.fromEntries(
    resources.map((resource) => [`GET ${path}/${resource.id}`, resource]),
  );
}

/** Where the screens of one thing are. */
export const AT = {
  open: `/examinations/${OPEN.id}`,
  draft: `/examinations/${DRAFT.id}`,
  closed: `/examinations/${CLOSED.id}`,
  practice: `/examinations/${PRACTICE.id}`,
  entry: `/examinations/${OPEN.id}/invigilation/${ENTRIES[2]?.id ?? ""}`,
  candidate: `/examinations/${DRAFT.id}/candidates/${ENTRIES[1]?.id ?? ""}`,
  result: `/examinations/${CLOSED.id}/results/${ATTEMPT}`,
  scored: `/examinations/${CLOSED.id}/results/${ATTEMPT}/${RESPONSE}`,
  taken: `/examinations/${CLOSED.id}/marking/sky/${RESPONSE}`,
  test: `/item-bank/${TEST.id}`,
  item: `/item-bank/${ITEM.id}`,
  passage: `/item-bank/${PASSAGE.id}`,
  questionSet: `/item-bank/${QUESTION_SET.id}`,
  group: `/candidates/groups/${GROUPS[0]?.id ?? ""}`,
  record: `/candidates/${RECORDS[2]?.id ?? ""}`,
  member: `/settings/staff-members/${MEMBERS[1]?.id ?? ""}`,
  former: `/settings/staff-members/${MEMBERS[3]?.id ?? ""}`,
  credential: `/settings/platform-credentials/${CREDENTIALS[0]?.id ?? ""}`,
} as const;

/** Where the result of the attempt shown is read. */
export const RESULT_READ = `GET /v1/attempts/${ATTEMPT}/result`;

/** What was corrected since the closed examination, the latest first. */
export const CORRECTED: readonly CorrectedContent[] = [
  {
    id: ITEM.id,
    kind: "item",
    title: ITEM.title,
    version: 1,
    corrected_at: "2027-01-09T07:40:00Z",
    corrected_by: ADMINISTRATOR.display_name,
    leaves_engine_score: false,
    differences: [],
    annulled_in: {
      examination: OPEN.id,
      title: OPEN.title,
      reason: "B and C are both right.",
    },
  },
  {
    id: TEST.id,
    kind: "test",
    title: TEST.title,
    version: 4,
    corrected_at: "2027-01-09T07:20:00Z",
    corrected_by: ADMINISTRATOR.display_name,
    scoring: ["conversion_table", "pass_mark"],
    items: [
      {
        id: ITEM.id,
        title: ITEM.title,
        version: 2,
        changes: ["key"],
        was_replaced: false,
      },
    ],
    marks_in_other_ranges: [
      {
        item: "Why the sky is blue",
        outcome: "SCORE",
        responses: 12,
        given: { minimum: 0, maximum: 10 },
        gives: { minimum: 0, maximum: 5 },
      },
    ],
    leaves_engine_score: false,
    differences: [],
  },
  {
    id: ITEM.id,
    kind: "item",
    title: ITEM.title,
    version: 2,
    corrected_at: "2027-01-09T06:05:00Z",
    corrected_by: "Fajar Nugroho",
    changes: ["key", "explanation"],
    leaves_engine_score: false,
    differences: [],
  },
];

/**
 * Later versions of questions since the closed examination: one that is
 * reworded, one whose right answer candidates did not have, one that is an
 * earlier version again, and one with another title.
 */
export const REWORDED: readonly CorrectedContent[] = (
  [
    { title: "Free fall", changes: ["key", "text"] },
    {
      title: "Speed of sound",
      changes: ["key", "text"],
      differences: [{ kind: "choice_missing" }],
    },
    {
      title: "Period of a pendulum",
      changes: ["key"],
      restored_version: 1,
      taken_back: {
        asked_at: "2027-01-09T06:40:00Z",
        asked_by: "Fajar Nugroho",
        reason: "The key was B, and C is right",
      },
    },
    { title: "Friction on a slope", changes: [] },
  ] as const
).map((question, index) => ({
  id: identifier("itm", index + 1),
  kind: "item",
  version: 3,
  corrected_at: "2027-01-09T07:20:00Z",
  corrected_by: ADMINISTRATOR.display_name,
  leaves_engine_score: false,
  differences: [],
  ...question,
}));

/**
 * What was changed since the open examination: its test, which holds a passage
 * as it was corrected; another passage, which it does not hold so yet; and a
 * question set.
 */
export const CHANGED_WHILE_OPEN: readonly CorrectedContent[] = [
  {
    id: TEST.id,
    kind: "test",
    title: TEST.title,
    version: 4,
    corrected_at: "2027-01-11T01:52:00Z",
    corrected_by: ADMINISTRATOR.display_name,
    items: [],
    passages: [PASSAGE.title],
    leaves_engine_score: false,
    differences: [],
  },
  {
    id: identifier("stm", 2),
    kind: "stimulus",
    title: "How a pendulum clock keeps time",
    version: 2,
    corrected_at: "2027-01-11T01:40:00Z",
    corrected_by: "Fajar Nugroho",
    leaves_engine_score: false,
    differences: [{ kind: "passage" }],
  },
  {
    id: QUESTION_SET.id,
    kind: "section",
    title: QUESTION_SET.title,
    version: 3,
    corrected_at: "2027-01-10T08:15:00Z",
    corrected_by: "Fajar Nugroho",
    leaves_engine_score: false,
    differences: [{ kind: "questions" }],
  },
];

/** What is answered of the examination `id`. */
function ofExamination(id: string): Answers {
  const at = `GET /v1/examinations/${id}`;
  return {
    [`${at}/entries`]: listing(ENTRIES),
    [`${at}/access-codes`]: page(CODES),
    [`${at}/observation`]: observed,
    [`${at}/observation/counts`]: COUNTS,
    [`${at}/incidents`]: page([]),
    [`${at}/report`]: ({ searchParams }: URL) =>
      reportIn(searchParams.get("room")),
    [`${at}/marking-progress`]: PROGRESS,
    [`${at}/own-marks`]: page(OWN_MARKS),
    [`${at}/markers`]: { markers: [] },
    [`${at}/markers/comparison`]: COMPARED,
    [`${at}/results`]: page(RESULTS),
    [`${at}/release`]: RELEASE,
    [`${at}/corrected-content`]: page(id === CLOSED.id ? CORRECTED : []),
    [`${at}/rescoring/changes`]: page(CHANGES),
    [`${at}/start-code`]: {
      code: "K7M2QX",
      changes_at: "2027-01-11T02:30:00Z",
    },
    ...each(`/v1/examinations/${id}/entries`, ENTRIES),
    ...Object.fromEntries(
      OBSERVED.map((entry) => [`${at}/entries/${entry.id}/observation`, entry]),
    ),
    ...Object.fromEntries(
      ENTRIES.map((entry) => [
        `${at}/entries/${entry.id}/record`,
        { ...RECORD, entry: entry.id },
      ]),
    ),
  };
}

/** What the platform answers for the organisation. */
export const ORGANIZATION: Answers = {
  "GET /v1/me": ADMINISTRATOR,
  "GET /v1/me/staff-sessions": page([
    {
      id: "sts_1",
      current: false,
      user_agent:
        "Mozilla/5.0 (iPhone; CPU iPhone OS 18_6 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1",
      started_at: "2027-01-08T02:05:00Z",
      last_request_at: "2027-01-10T09:40:00Z",
    },
    {
      id: "sts_2",
      current: true,
      user_agent:
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36",
      started_at: "2027-01-11T01:05:00Z",
      last_request_at: "2027-01-11T02:19:00Z",
    },
  ]),
  "GET /v1/organization": {
    photo_retention_days: 30,
    examination_retention_days: 365,
    next_examination_deletion: {
      deletes_at: "2027-01-15T03:00:00Z",
      examination: identifier("exm", 5),
      title: "Chemistry, final 2025",
      count: 3,
    },
  } satisfies Organization,
  "GET /v1/examinations": listed,
  "GET /v1/examinations-to-mark": page([
    {
      id: CLOSED.id,
      title: CLOSED.title,
      responses: PROGRESS.items[0]?.responses,
    },
  ]),
  "GET /v1/examinations-marked": page([
    { id: PRACTICE.id, title: PRACTICE.title },
  ]),
  ...each("/v1/examinations", EXAMINATIONS),
  ...ofExamination(OPEN.id),
  ...ofExamination(DRAFT.id),
  ...ofExamination(CLOSED.id),
  ...ofExamination(PRACTICE.id),
  [RESULT_READ]: RESULT,
  [`GET /v1/attempts/${ATTEMPT}/result/items/I12`]: {
    title: TAKEN.title,
    kernel_url: TAKEN.kernel_url,
    markup: ESSAY,
    stimuli: [],
    responses: RESPONSES,
    outcomes: [
      { identifier: "SCORE", value: { base: { float: 3 } }, maximum: 5 },
    ],
  },
  [`GET /v1/responses/${RESPONSE}`]: TAKEN,
  [`GET /v1/responses/${RESPONSE}/marks`]: MARKS,
  "GET /v1/tests": page([TEST]),
  ...each("/v1/tests", [TEST]),
  [`GET /v1/tests/${TEST.id}/assembly`]: ASSEMBLY,
  [`GET /v1/content/${TEST.id}/examinations`]: page([]),
  "GET /v1/content": foundIn([...CONTENT, QUESTION_SET]),
  [`GET /v1/content/${ITEM.id}/versions/1`]: FILES.pendulum,
  [`GET /v1/questions/${ITEM.id}`]: QUESTION,
  [`GET /v1/content/${ITEM.id}/references`]: page(REFERENCES),
  [`GET /v1/content/${ITEM.id}/examinations`]: page(HOLDING),
  ...each("/v1/content", [PASSAGE]),
  [`GET /v1/content/${PASSAGE.id}/versions/1/description`]: PASSAGE_DESCRIPTION,
  [`GET /v1/passages/${PASSAGE.id}`]: STORED_PASSAGE,
  [`GET /v1/content/${PASSAGE.id}/examinations`]: page(HOLDING),
  [`GET /v1/content/${PASSAGE.id}/references`]: page([
    {
      id: identifier("itm", 7),
      kind: "item",
      title: "What do the fans of sand and clay show?",
      version: 1,
      referenced_versions: [1],
    },
    {
      id: identifier("itm", 8),
      kind: "item",
      title: "Why were the stones round?",
      version: 1,
      referenced_versions: [1],
    },
  ]),
  ...each("/v1/content", [QUESTION_SET]),
  ...Object.fromEntries(
    [1, 2].map((version) => [
      `GET /v1/content/${QUESTION_SET.id}/versions/${String(version)}/description`,
      {
        ...ITEM_DESCRIPTION,
        title: QUESTION_SET.title,
        question_kinds: [],
        outcomes: [],
      },
    ]),
  ),
  [`GET /v1/question-sets/${QUESTION_SET.id}`]: STORED_SET,
  [`GET /v1/content/${QUESTION_SET.id}/references`]: page([
    { ...TESTED, referenced_versions: [2], examinations: 1 },
    {
      ...TESTED,
      id: identifier("tst", 2),
      title: "Motion in a straight line",
      version: 1,
      referenced_versions: [1],
      examinations: 3,
    },
  ]),
  "GET /v1/test-templates": TEST_TEMPLATES,
  ...each("/v1/test-templates", [CIVIL_SERVICE, ENGLISH_FOR_GUIDES]),
  "GET /v1/topics": page([{ topic: "Mechanics" }, { topic: "Optics" }]),
  ...each("/v1/content", CONTENT),
  ...Object.fromEntries(
    CONTENT.flatMap(({ id, kind }) =>
      [1, 2, 3].map((version) => [
        `GET /v1/content/${id}/versions/${String(version)}/description`,
        kind === "test" ? DESCRIPTION : ITEM_DESCRIPTION,
      ]),
    ),
  ),
  "GET /v1/candidate-records": page(RECORDS),
  ...each("/v1/candidate-records", RECORDS),
  ...Object.fromEntries(
    RECORDS.map(({ id }) => [
      `GET /v1/candidate-records/${id}/additional-times`,
      page([]),
    ]),
  ),
  ...Object.fromEntries(
    RECORDS.map(({ id }) => [
      `GET /v1/candidate-records/${id}/results`,
      page([
        {
          ...RESULTS[2],
          examination: CLOSED.id,
          examination_title: CLOSED.title,
        },
      ]),
    ]),
  ),
  "GET /v1/groups": page(GROUPS),
  ...each("/v1/groups", GROUPS),
  "GET /v1/staff-members": page(MEMBERS),
  ...each("/v1/staff-members", MEMBERS),
  "GET /v1/platform-credentials": page(CREDENTIALS),
  ...each("/v1/platform-credentials", CREDENTIALS),
  "GET /v1/audit-records": page(AUDITED),
};
