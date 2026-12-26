/**
 * A question as its author has it, before it is saved: what it asks, what
 * stands beside that whatever its kind, and what keeps it from being whole.
 */
import type { Question, StoredQuestion } from "@provatia/platform-client";

import { isTooLong } from "../topic.tsx";
import { aidFaults, aidMembers, type Aids, aidsOf, NO_AIDS } from "./aids.ts";
import { type Asked, type Fault, placeOf } from "./answers/asked.ts";
import { answersOf } from "./answers/kinds.ts";
import { lookFaults, lookRead } from "./answers/look.ts";
import {
  answerFaults,
  askedMembers,
  costFaults,
  emptyAsked,
  emptyParts,
  partsOf,
  pointsFaults,
  textsOf,
} from "./answers/parts.ts";
import { rightAnswers } from "./answers/right-answers.ts";
import {
  hasWords,
  soundsOf,
  statedSounds,
  textFaults,
  titleFor,
} from "./answers/texts.ts";
import { nameAtHead } from "./files.tsx";
import {
  hasUndescribed,
  isBlank,
  markedPlacesOf,
  markupIn,
  rootOf,
  saysAsTitle,
} from "./words.ts";

/**
 * Where a new question is that was begun with `query`, such as the passage it
 * is about: its screen, that of its preview, and the key it is kept under
 * while it is not saved.
 */
export function newQuestionAt(query: URLSearchParams): {
  readonly path: string;
  readonly previewPath: string;
  readonly draftKey: string;
} {
  const begun = query.toString();
  const search = begun && `?${begun}`;
  return {
    path: `/item-bank/questions/new${search}`,
    previewPath: `/item-bank/questions/new/preview${search}`,
    draftKey: `question ${begun}`.trim(),
  };
}

/** The key under which a change of the question `id` is held. */
export function changeKey(id: string): string {
  return `change of ${id}`;
}

/** A question as it is written. */
export interface Draft extends Asked {
  /** What candidates read before the question, as markup; empty for none. */
  readonly instructions: string;
  /** Why the right answer is right, as markup; empty for none. */
  readonly explanation: string;
  /** The topic it is filed under, empty for none. */
  readonly topic: string;
  /** The passage a new question is about. */
  readonly passage?: string | undefined;
  /** The question it changes, with the version that was read. */
  readonly changes?: { readonly item: string; readonly version: number };
  /** The root of its files, once it has one. */
  readonly root?: string | undefined;
  /** The path of its document in the root, against which its files resolve. */
  readonly path: string;
  /** What stands for the words and the videos of all its texts. */
  readonly aids: Aids;
  /** The title it was given, which this screen does not show. */
  readonly title?: string | undefined;
  /** Whether each of its right answers is a question of its own. */
  readonly isQuestionEach?: boolean | undefined;
  /** How many questions it stands for while they are not. */
  readonly questions?: number | undefined;
}

/** The question an author starts from, as `emptyAsked` has it. */
export function emptyDraft(
  language: string,
  columns: readonly string[],
): Draft {
  const asked = emptyAsked(language, columns);
  return {
    ...asked,
    parts: emptyParts(asked),
    instructions: "",
    explanation: "",
    topic: "",
    path: "",
    aids: NO_AIDS,
  };
}

/** How many questions of a paper `draft` stands for. */
export function questionsIn(draft: Draft): number {
  return draft.isQuestionEach === true
    ? Math.max(rightAnswers(draft), 1)
    : (draft.questions ?? 1);
}

/** The title that `question` has where its author stated none. */
function madeTitle(asked: Asked): string | undefined {
  const [{ text }, ...parts] = textsOf(asked);
  return titleFor(
    text,
    parts.map((part) => part.text),
  );
}

/** Each `id` by which `question` names a line, a part, or a place of a text. */
function namesIn(question: Question): readonly string[] {
  const names: string[] = [];
  JSON.stringify(question, (member, value: unknown) => {
    if (typeof value === "string") {
      if (member === "id") {
        names.push(value);
      } else if (member === "text") {
        names.push(...markedPlacesOf(value, "word").map(({ id }) => id));
      }
    }
    return value;
  });
  return names;
}

/** Whether nobody finds `draft` in a list, unless it was given a title. */
function isNameless(draft: Asked): boolean {
  // A title is made of a word, or of a picture that is described.
  return !hasWords(draft.text) && madeTitle(draft) === undefined;
}

/**
 * The draft that states what the question `stored` does, filed under `topic`,
 * beside what `empty` has of the other kinds, or `undefined` for a question
 * that is not written here.
 */
function writtenOf(
  { question, root, path }: StoredQuestion,
  topic: string,
  empty: Draft,
): Draft | undefined {
  // An imported item may lack one, which its author adds.
  const { language = empty.language } = question;
  const answers =
    question.kind === "parts"
      ? partsOf(
          question,
          question.sounds ?? [],
          emptyAsked(
            language,
            empty.columns.map(({ text }) => text),
          ),
        )
      : answersOf(question);
  if (answers === undefined) {
    return undefined;
  }
  const { title } = question;
  const text = question.text ?? "";
  const asked = { ...empty, ...answers, text };
  const { questions = 1 } = question;
  const isQuestionEach = questions > 1 && questions === rightAnswers(asked);
  return {
    ...asked,
    language,
    sounds: soundsOf(text, question.sounds ?? []),
    points: question.points?.toString() ?? empty.points,
    look: lookRead(answers.kind, question.look),
    instructions: question.instructions ?? "",
    explanation: question.explanation ?? "",
    topic,
    root,
    path,
    spent: namesIn(question),
    aids: aidsOf(question),
    isQuestionEach,
    questions: isQuestionEach ? 1 : questions,
    // A title made of the first words follows them as they change.
    ...(title !== undefined &&
      !(hasWords(text) && saysAsTitle(text, title)) &&
      title !== madeTitle(asked) && { title }),
  };
}

/** {@link writtenOf} as a change of the question `stored`. */
export function draftOf(
  stored: StoredQuestion,
  topic: string,
  empty: Draft,
): Draft | undefined {
  const { id: item, version } = stored;
  const draft = writtenOf(stored, topic, empty);
  return draft && { ...draft, changes: { item, version } };
}

/** The members of a question that hold markup. */
const MARKUP = /^(text|instructions|explanation|guide|transcript)$/;

/** `stored` as it names its files from the head of its root. */
function atHead(stored: StoredQuestion): StoredQuestion {
  const { path, question } = stored;
  const renamed = (member: string, value: unknown): unknown => {
    if (typeof value !== "string") {
      return value;
    }
    if (member === "file") {
      return nameAtHead(path, value);
    }
    if (!MARKUP.test(member) || !value.includes(" src=")) {
      return value;
    }
    const root = rootOf(value);
    for (const element of root.querySelectorAll("[src]")) {
      const source = element.getAttribute("src") ?? "";
      element.setAttribute("src", nameAtHead(path, source));
    }
    return markupIn(root);
  };
  return {
    ...stored,
    path: "",
    question: path.includes("/")
      ? (JSON.parse(JSON.stringify(question), renamed) as Question)
      : question,
  };
}

/**
 * {@link writtenOf} as a new question like `stored`, which is stored beside
 * its files. Its title is made of its own words: that of the first, which the
 * screen does not show, would name two.
 */
export function likeOf(
  stored: StoredQuestion,
  topic: string,
  empty: Draft,
): Draft | undefined {
  const draft = writtenOf(atHead(stored), topic, empty);
  return (
    draft && {
      ...draft,
      passage: stored.passage,
      title: isNameless(draft) ? draft.title : undefined,
    }
  );
}

/**
 * `draft`, which was new or a change, as a change of `stored`, an earlier
 * state of it.
 */
export function asChangeOf(
  draft: Draft,
  { id: item, version, question, root, path }: StoredQuestion,
): Draft {
  return {
    ...draft,
    root,
    path,
    changes: { item, version },
    spent: [...(draft.spent ?? []), ...namesIn(question)],
  };
}

/** What the text `name` of `draft` lacks. */
function writtenFaults(
  draft: Draft,
  name: "explanation" | "instructions",
): readonly Fault[] {
  return hasUndescribed(draft[name])
    ? [{ kind: "description", at: placeOf(name) }]
    : [];
}

/** What `draft` lacks, in the order of the screen. */
export function faultsOf(draft: Draft): readonly Fault[] {
  const { kind, text, sounds, aids, topic, title } = draft;
  const faults = [
    ...textFaults(text, sounds, placeOf, { isOptional: kind === "parts" }),
    ...aidFaults(text, aids, placeOf),
    ...answerFaults(draft, placeOf, aids),
    ...pointsFaults(draft, placeOf),
  ];
  if (isTooLong(topic)) {
    faults.push({ kind: "topic", at: placeOf("topic") });
  }
  faults.push(
    ...writtenFaults(draft, "explanation"),
    ...costFaults(draft, placeOf),
    ...lookFaults(draft, placeOf),
    ...writtenFaults(draft, "instructions"),
  );
  return faults.length === 0 && title === undefined && isNameless(draft)
    ? [{ kind: "text", at: placeOf("text") }]
    : faults;
}

/** The question that `draft` states, or `undefined` while it is not whole. */
export function questionOf(draft: Draft): Question | undefined {
  if (faultsOf(draft).length > 0) {
    return undefined;
  }
  const { language, instructions, explanation, aids } = draft;
  const questions = questionsIn(draft);
  const title = draft.title ?? madeTitle(draft);
  const sounds = textsOf(draft).flatMap((each) =>
    statedSounds(each.text, each.sounds),
  );
  const question = {
    ...(title === undefined ? {} : { title }),
    language,
    ...(sounds.length === 0 ? {} : { sounds }),
    ...(isBlank(instructions) ? {} : { instructions }),
    ...(isBlank(explanation) ? {} : { explanation }),
    ...(questions === 1 ? {} : { questions }),
    ...askedMembers(draft),
  };
  return { ...question, ...aidMembers(question, aids) } as Question;
}

/** What the API is asked to save of `draft`, `undefined` while it lacks any. */
export function requestOf(draft: Draft): object | undefined {
  const question = questionOf(draft);
  const { changes, passage, root } = draft;
  if (question === undefined) {
    return undefined;
  }
  if (changes !== undefined) {
    return { ...question, version: changes.version };
  }
  // A question about a passage lies where the passage does.
  return passage === undefined
    ? { ...question, ...(root === undefined ? {} : { root }) }
    : { ...question, passage };
}
