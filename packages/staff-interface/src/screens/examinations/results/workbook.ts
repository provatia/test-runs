/**
 * The results of an examination as a workbook for people, made of the
 * platform's comma-separated values: the results, with each moment by the
 * clock of whoever saves them, whose time zone its heading names, what the
 * answers say of each question, and every answer. The headings and the states
 * are in the language of the interface.
 */
import type {
  Entry,
  Examination,
  QtiValue,
  ReleaseCounts,
} from "@provatia/platform-client";

import { sentenceCase } from "../../../language/sentence-case.ts";
import type { Language, Strings } from "../../../locales/locale.ts";
import type {
  ExaminationsStrings,
  ListEntryStrings,
} from "../../../locales/part-strings.ts";
import { separatedRows } from "../../../spreadsheets/separated-values.ts";
import {
  type CellValue,
  cutTo,
  MAX_ROWS,
  type Sheet,
  writeSheets,
} from "../../../spreadsheets/workbook.ts";
import { printedMoment } from "../../../time/shown.ts";
import { timeZoneName } from "@provatia/player-components/time-zone";
import { standingOf } from "../entering.ts";
import { type NamedOutcome, ofWholeTest } from "../outcomes.ts";
import {
  type GivenAnswer,
  judge,
  type JudgedQuestion,
  readAnswers,
} from "./answers.ts";
import { shownValue } from "./values.tsx";

type Words = ExaminationsStrings["results"];

/** What the words of a workbook are taken from. */
export interface WorkbookWords {
  readonly examinations: ExaminationsStrings;
  readonly list: ListEntryStrings;
  readonly scores: Strings["scores"];
}

/** What a workbook says of its examination beside what is exported. */
export interface OfExamination {
  readonly state: Examination["state"];
  /** The outcomes of its test, none for whoever may not read it. */
  readonly outcomes: readonly NamedOutcome[];
  readonly counts: Pick<ReleaseCounts, "keys_to_check" | "keys_counted">;
  /** The instant at which its results were asked for. */
  readonly asked: string;
}

/** The states of an entry whose candidate has made no attempt. */
const UNATTEMPTED: readonly Entry["state"][] = [
  "absent",
  "waiting",
  "admitted",
  "refused",
];

/** Whether the ranks are final, which the heading of their column says. */
const IS_RANK_FINAL = "rank_final";

/** The columns of the platform that a program alone has a use for. */
const OF_PROGRAMS: ReadonlySet<string> = new Set(["attempt_id", IS_RANK_FINAL]);

/** The most frequent answers to a question that are named. */
const NAMED_ANSWERS = 10;

/** The characters of an answer that name it. */
const NAME_CHARACTERS = 100;

/**
 * The bytes of the table of the answers that a workbook is made of at most:
 * the characters of the longest string of Chromium, whose `Blob.text()` gives
 * an empty one for a longer file.
 */
const MAX_ANSWERS_BYTES = 536_870_888;

/** A number as the platform writes one, so that a text such as `0042` is none. */
const NUMBER = /^-?(?:0|[1-9]\d*)(?:\.\d+)?(?:e[-+]?\d+)?$/i;

/** The platform's own columns that hold a moment. */
const MOMENTS: ReadonlySet<string> = new Set([
  "started_at",
  "completed_at",
  "released_at",
]);

/**
 * A column of a sheet: its heading, its cell in the row of a value, and
 * whether it tells what was asked or answered.
 */
type Column<Value> = readonly [
  heading: string,
  cellOf: (value: Value) => CellValue,
  tells?: "content",
];

/**
 * The sheet `name` of `values`, a row each, with those of `all` columns that
 * whoever saves it may read: the answers come without titles to who reads no
 * content.
 */
function sheetOf<Value>(
  name: string,
  all: readonly Column<Value>[],
  values: Iterable<Value>,
  readsContent: boolean,
): Sheet {
  const columns = all.filter(([, , tells]) => readsContent || !tells);
  function* rows() {
    for (const value of values) {
      yield columns.map(([, cellOf]) => cellOf(value));
    }
  }
  return { name, headings: columns.map(([heading]) => heading), rows: rows() };
}

/** The number of a question, and the last one of an item of several. */
function numberOf({
  question,
  lastQuestion,
}: Pick<JudgedQuestion, "lastQuestion" | "question">): CellValue {
  return question === undefined || lastQuestion === undefined
    ? question
    : `${String(question)}–${String(lastQuestion)}`;
}

/** `share` as a percentage with one decimal. */
function percent(share: number | undefined): CellValue {
  return share === undefined ? undefined : Math.round(share * 1000) / 10;
}

/** The sheet of `questions`, whose keys the assessment platform checked or not. */
function questionsSheet(
  questions: readonly JudgedQuestion[],
  { questions: words }: Words,
  {
    readsContent,
    areChecked,
  }: { readonly readsContent: boolean; readonly areChecked: boolean },
): Sheet {
  const { headings } = words;
  return sheetOf<JudgedQuestion>(
    words.sheet,
    [
      [headings.question, numberOf],
      [headings.title, ({ title }) => title, "content"],
      [
        areChecked ? headings.doubt : headings.doubtUnchecked,
        ({ doubt, isAnnulled }) =>
          isAnnulled ? words.annulled : doubt && words.doubts[doubt],
      ],
      [headings.opened, ({ opened }) => opened],
      [headings.right, ({ right }) => right],
      [
        headings.shareRight,
        ({ right, judged }) =>
          percent(right === undefined ? undefined : right / judged),
      ],
      [headings.restOfRight, ({ restOfRight }) => percent(restOfRight)],
      [headings.restOfOthers, ({ restOfOthers }) => percent(restOfOthers)],
      [headings.rightAnswer, ({ rightAnswer }) => rightAnswer, "content"],
      [
        headings.answers,
        ({ answers }) =>
          answers
            .slice(0, NAMED_ANSWERS)
            .map(
              ([answer, count]) =>
                `${answer === "" ? words.unanswered : cutTo(NAME_CHARACTERS, answer)}: ${String(count)}`,
            )
            .join("; "),
        "content",
      ],
      [
        headings.averageScore,
        ({ score }) =>
          score === undefined ? undefined : Math.round(score * 100) / 100,
      ],
      [headings.maximum, ({ maximum }) => maximum],
    ],
    questions,
    readsContent,
  );
}

/** The part of `values` from the place `from` on, `count` at most. */
function* part<Value>(
  values: Iterable<Value>,
  from: number,
  count: number,
): Generator<Value> {
  let place = 0;
  for (const value of values) {
    if (place >= from + count) {
      return;
    }
    if (place >= from) {
      yield value;
    }
    place += 1;
  }
}

/**
 * The sheets of the `count` answers of `exported`: a further one for those
 * that the one before has no room for.
 */
function answersSheets(
  exported: string,
  { count, readsContent }: { count: number; readsContent: boolean },
  words: Words,
  { headings: listed }: ListEntryStrings,
): readonly Sheet[] {
  const { headings, ...of } = words.questions;
  const columns: readonly Column<GivenAnswer>[] = [
    [listed.reference, ({ reference }) => reference],
    [listed.name, ({ name }) => name],
    [words.exportHeadings.attempt, ({ attempt }) => attempt],
    [headings.question, numberOf],
    [headings.title, ({ title }) => title, "content"],
    [headings.answer, ({ answer }) => answer, "content"],
    [headings.rightAnswer, ({ rightAnswer }) => rightAnswer, "content"],
    [
      headings.isRight,
      ({ isAnnulled, isOpened, isRight }) =>
        isAnnulled
          ? of.annulled
          : isOpened
            ? isRight === undefined
              ? undefined
              : words[isRight ? "yes" : "no"]
            : of.neverOpened,
    ],
    [headings.score, ({ score }) => score],
    [headings.maximum, ({ maximum }) => maximum],
  ];
  return Array.from({ length: Math.ceil(count / MAX_ROWS) }, (_, place) =>
    sheetOf(
      place === 0 ? of.answersSheet : `${of.answersSheet} ${String(place + 1)}`,
      columns,
      part(readAnswers(exported), place * MAX_ROWS, MAX_ROWS),
      readsContent,
    ),
  );
}

/**
 * The sheet of the results `exported`. A score without a label is headed by
 * what the screens call it, and one that is another over again is left out;
 * beside a score out of 100 it is the points, which stand once.
 */
function resultsSheet(
  exported: string,
  { state, outcomes, asked }: OfExamination,
  { examinations, list: { headings }, scores }: WorkbookWords,
  language: Language,
): Sheet {
  const { results: words } = examinations;
  const [first, ...rows] = separatedRows(exported);
  const isFinal = first?.cells.indexOf(IS_RANK_FINAL) ?? -1;
  const { rankSoFar, ...ownHeadings } = words.exportHeadings;
  const named: Readonly<Record<string, string>> = {
    reference: headings.reference,
    name: headings.name,
    room: headings.room,
    groups: headings.groups,
    ...ownHeadings,
    ...(rows.some(({ cells }) => cells[isFinal] === "false")
      ? { rank: rankSoFar }
      : {}),
  };
  const statuses: Readonly<Record<string, string>> = {
    ...words.statuses,
    ...Object.fromEntries(
      UNATTEMPTED.map((of) => [
        of,
        sentenceCase(
          standingOf(of, state, examinations.examinations),
          language,
        ),
      ]),
    ),
  };
  const unlabelled = new Map(
    outcomes
      .filter(({ label }) => label === undefined)
      .map((outcome) => [outcome.identifier, outcome]),
  );
  // The platform's own columns come before those of the test's outcomes,
  // whatever these are named.
  const columns = (first?.cells ?? [])
    .map((name, place, names) => ({
      name,
      place,
      isOwn: Object.hasOwn(named, name) && names.indexOf(name) === place,
    }))
    .filter(({ name, place }, _, all) =>
      OF_PROGRAMS.has(name)
        ? all.findIndex((other) => other.name === name) !== place
        : true,
    )
    .map((column) => ({
      ...column,
      isRepeated:
        !column.isOwn && unlabelled.get(column.name)?.isRepeated === true,
    }))
    .filter(
      ({ place, isOwn, isRepeated }, _, all) =>
        isOwn ||
        !isRepeated ||
        !all.some(
          (other) =>
            !other.isOwn &&
            (!other.isRepeated || other.place < place) &&
            rows.every(({ cells }) => cells[other.place] === cells[place]),
        ),
    );
  // A cell of a spreadsheet holds no time zone, and the file is passed on.
  const headingOf = (name: string) =>
    MOMENTS.has(name)
      ? `${named[name] ?? name} (${timeZoneName(language)})`
      : (named[name] ?? name);
  const scoreOf = (name: string, isRepeated: boolean) =>
    isRepeated
      ? words.questions.headings.score
      : (unlabelled.get(name)?.name ?? ofWholeTest(name, scores) ?? name);
  const valueOf = (cell: string, column?: string): CellValue => {
    if (column !== undefined && MOMENTS.has(column)) {
      return cell === "" ? undefined : new Date(cell);
    }
    // What starts so is a value in the JSON binding of QTI values.
    if (column === undefined && cell.startsWith("{")) {
      return shownValue(JSON.parse(cell) as QtiValue, language, words);
    }
    switch (column) {
      case "status":
        return statuses[cell] ?? cell;
      case "report_number":
      case "withdrawn_report_numbers":
        // One of digits alone would lose its zeros as a number.
        return cell;
      case "attempt":
      case "rank":
      case "withdrawn":
      case "terminated":
      case "within_cut":
      case undefined:
        return cell === "true"
          ? words.yes
          : cell === "false"
            ? words.no
            : NUMBER.test(cell)
              ? Number(cell)
              : cell;
      default:
        return cell;
    }
  };
  const written = rows.map(({ cells }) =>
    columns.map(({ name, place, isOwn }) =>
      valueOf(cells[place] ?? "", isOwn ? name : undefined),
    ),
  );
  return {
    name: words.title,
    // Whoever is given the file sees there whether it is older than another.
    headings: [
      ...columns.map(({ name, isOwn, isRepeated }) =>
        isOwn ? headingOf(name) : scoreOf(name, isRepeated),
      ),
      words.asOf(printedMoment(asked, language)),
    ],
    rows: written,
    areNumbers: columns.map((_, column) =>
      written.some((row) => typeof row[column] === "number"),
    ),
  };
}

/** Whether there are answers `answered`, and a workbook takes them. */
export function takesAnswers(answered: Blob | undefined): answered is Blob {
  return answered !== undefined && answered.size <= MAX_ANSWERS_BYTES;
}

/**
 * The workbook of the results `exported` of the examination `of` and of their
 * answers `answered`, where it takes them, which names the keys in doubt among
 * those counted.
 */
export async function resultsWorkbook(
  exported: Blob,
  answered: Blob | undefined,
  of: OfExamination,
  words: WorkbookWords,
  language: Language,
): Promise<Blob> {
  const { counts } = of;
  const { results } = words.examinations;
  const answers = takesAnswers(answered) ? await answered.text() : "";
  const { count, questions } = judge(
    readAnswers(answers),
    counts.keys_to_check,
  );
  const readsContent = questions.some(({ title }) => title !== "");
  return writeSheets([
    resultsSheet(await exported.text(), of, words, language),
    ...(count === 0
      ? []
      : [
          questionsSheet(questions, results, {
            readsContent,
            areChecked: counts.keys_counted,
          }),
          ...answersSheets(
            answers,
            { count, readsContent },
            results,
            words.list,
          ),
        ]),
  ]);
}
