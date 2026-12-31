/**
 * A question that was read of a pasted text: as candidates will see it, with
 * what is to be known of it before it is saved, and the fields of what the
 * text left open.
 */
import { Fragment, type ReactNode, useState } from "react";

import {
  Highlight,
  RadioGroup,
  Select,
  TextField,
} from "../../../../components/index.ts";
import { Details } from "../../../../forms/form.tsx";
import { useLanguage, useStrings } from "../../../../locales/localization.tsx";
import { questionStrings } from "../../../../locales/part-strings.ts";
import type { Answers } from "../../answer-points.ts";
import { isPoints, pointsOf, twinOf } from "../answers/asked.ts";
import { TextShown } from "../shown.tsx";
import { Descriptions } from "../text/pictures.tsx";
import { wordsOf } from "./marked.ts";
import {
  askedOf,
  bestOf,
  isAnswered,
  isEssay,
  numbersOfPictures,
  paragraphsOf,
  type PastedPictures,
  type PlainQuestion,
  type PlainStatements,
  rightIn,
  titleOf,
} from "./plain-question.ts";
import { type Block, OR } from "./reading/blocks.ts";
import type { LeftOut } from "./reading/marks.ts";

/** A question that was saved, which may have changed here since. */
interface SavedQuestion {
  readonly item: string;
  readonly version: number;
  /** The content it was saved with, as a {@link Found} has it. */
  readonly content: string;
  /** The topic it was filed under, empty for none. */
  readonly topic: string;
}

/** What is entered of the questions, each known by its words. */
export interface Entered {
  readonly language: string;
  /** The topic all of them are filed under, empty for none. */
  readonly topic: string;
  /** The root of their pictures, once one is stored. */
  readonly root?: string;
  readonly pictures: PastedPictures;
  /** The points each gives that has none in `ownPoints`. */
  readonly points: string;
  /** Those of one question, or of an option by its question and its letter. */
  readonly ownPoints: Readonly<Record<string, string>>;
  /** What a wrong answer costs, where it may cost anything. */
  readonly wrongCosts?: string | undefined;
  /**
   * The right option of a question, or the column of a statement by its
   * question and its own `id`, that was chosen here.
   */
  readonly rights: Readonly<Record<string, string | undefined>>;
  readonly saved: Readonly<Record<string, SavedQuestion>>;
}

/** A block that was read as a question. */
type Asking = Extract<Block, { kind: "question" }>;

/** Each block that holds one and the same question. */
type Copies = readonly [Asking, ...Asking[]];

/** A question that was read, and what is known of it here. */
export interface Found {
  /** Its number in the text, or its place where not each has its own. */
  readonly number: number;
  /** Its words, by which it is known however the text around it changes. */
  readonly words: string;
  /** What it is named by: its text, or else a picture, or a line beneath. */
  readonly name: string;
  readonly block: Asking;
  /** Whether the text holds it more than once. */
  readonly isRepeated: boolean;
  /** It, with what was entered here where the text leaves it open. */
  readonly question: PlainQuestion;
  /**
   * Whether nobody has said yet what one of its pictures shows, or none of
   * them shows anything where it holds nothing else.
   */
  readonly isUndescribed: boolean;
  /** What it gives, unless each of its options gives points of its own. */
  readonly points: string | undefined;
  /** All that is saved of it, by which a change since is known. */
  readonly content: string;
  /** The item it is saved as, if it is, as it stands here and in its topic. */
  readonly item: string | undefined;
}

/** Where something of the option or the statement `id` of a question is entered. */
function placeOf(words: string, id: string): string {
  return `${words} ${id}`;
}

/** `judged` with the column that `rightOf` gives for each statement. */
function judgedWith(
  judged: PlainStatements | undefined,
  rightOf: (
    statement: PlainStatements["statements"][number],
    index: number,
  ) => string | undefined,
): PlainStatements | undefined {
  return (
    judged && {
      ...judged,
      statements: judged.statements.map((statement, index) => ({
        ...statement,
        right: rightOf(statement, index),
      })),
    }
  );
}

/** The points that `options` state, each behind its letter. */
function givenBy(options: PlainQuestion["options"]): string {
  return options
    .flatMap(({ id, points }) =>
      points === undefined ? [] : [`${id} ${points}`],
    )
    .join(", ");
}

/**
 * What `copies` say together. An answer counts where they state no other, and
 * so do the column of a statement and the points of an option.
 */
function joined(copies: Copies): Asking {
  const [first] = copies;
  const said = (of: (copy: Asking) => string | undefined) => [
    ...new Set(copies.map(of).filter((each) => each !== undefined)),
  ];
  const lines = (of: (question: PlainQuestion) => string | undefined) =>
    said(({ question }) => of(question)).join("\n") || undefined;
  const alone = (of: (question: PlainQuestion) => string | undefined) => {
    const all = said(({ question }) => of(question));
    return all.length > 1 ? undefined : all[0];
  };
  const answers = said(
    ({ question, unclear }) => question.right.join(", ") || unclear,
  );
  const answered = copies.find(({ question }) => question.right.length > 0);
  const right = answers.length > 1 ? [] : (answered?.question.right ?? []);
  const areGivenTwice = first.question.options.some(
    (_option, index) =>
      said(({ question }) => question.options[index]?.points).length > 1,
  );
  const unclear = [
    ...(right.length === 0 ? answers : []),
    ...(areGivenTwice
      ? said(({ question }) => givenBy(question.options) || undefined)
      : []),
  ];
  return {
    ...first,
    question: {
      ...first.question,
      options: first.question.options.map((option, index) => ({
        ...option,
        points: alone(({ options }) => options[index]?.points),
      })),
      judged: judgedWith(first.question.judged, (_statement, index) =>
        alone(({ judged }) => judged?.statements[index]?.right),
      ),
      right,
      guide: lines(({ guide }) => guide),
      explanation: lines(({ explanation }) => explanation),
    },
    unclear: unclear.join(OR) || undefined,
    leftOut: [...new Set(copies.flatMap(({ leftOut }) => leftOut))],
  };
}

/** The questions of `blocks`, one of each that is there twice. */
export function foundOf(
  blocks: readonly Block[],
  entered: Entered,
): readonly Found[] {
  const { pictures, rights, ownPoints, saved } = entered;
  const topic = entered.topic.trim();
  const asked = new Map<string, Copies>();
  for (const block of blocks) {
    if (block.kind === "question") {
      const { text, options, judged } = block.question;
      const words = JSON.stringify(
        [[{ text }], options, judged?.columns, judged?.statements].map(
          (lines = []) => lines.map((line) => line.text),
        ),
      );
      const before = asked.get(words);
      asked.set(words, before === undefined ? [block] : [...before, block]);
    }
  }
  const all = Array.from(asked, ([words, copies]) => {
    const block = joined(copies);
    const { question: read } = block;
    const scored = read.options.map((option) => ({
      ...option,
      points: option.points ?? ownPoints[placeOf(words, option.id)],
    }));
    const isByOption = read.options.some((each) => each.points !== undefined);
    const question = isByOption
      ? { ...read, options: scored, right: bestOf(scored) }
      : {
          ...read,
          right:
            read.right.length > 0 ? read.right : [rights[words] ?? []].flat(),
          judged: judgedWith(
            read.judged,
            ({ id, right = rights[placeOf(words, id)] }) => right,
          ),
        };
    const points = isByOption
      ? undefined
      : (ownPoints[words] ?? entered.points);
    const name = titleOf(question, pictures);
    const shown = numbersOfPictures(question).map((number) => pictures[number]);
    const { language, wrongCosts } = entered;
    const content = JSON.stringify([
      question,
      points,
      wrongCosts,
      language,
      shown,
    ]);
    const { [words]: known } = saved;
    return {
      words,
      name,
      block,
      isRepeated: copies.length > 1,
      question,
      isUndescribed: name === "" || shown.some((each) => each?.alt === null),
      points,
      content,
      item:
        known?.content === content && known.topic === topic
          ? known.item
          : undefined,
    };
  });
  const numbers = all.flatMap(({ block: { number = [] } }) => number);
  const areNumbered = new Set(numbers).size === all.length;
  return all.map((each, index) => ({
    ...each,
    number: (areNumbered ? numbers[index] : undefined) ?? index + 1,
  }));
}

/** The dot that parts a highlight from the words before it. */
function Dot(): ReactNode {
  return <span className="staff-question-dot">{" \u00b7 "}</span>;
}

/** Says each kind of thing in `leftOut`. */
export function LeftOutNote({
  leftOut,
}: {
  readonly leftOut: readonly LeftOut[];
}): ReactNode {
  const { paste: words } = questionStrings.useStrings();
  return leftOut.map((kind, index) => (
    <span key={kind}>
      {index === 0 ? null : <Dot />}
      <Highlight>{words.leftOut[kind]}</Highlight>
    </span>
  ));
}

/**
 * Each option or statement that reads the same as one before it, and that one,
 * a statement by what `nameOf` gives for its number.
 */
export function twinsOf(
  { options, judged }: PlainQuestion,
  nameOf: (number: number) => string,
): readonly { readonly name: string; readonly twin: string }[] {
  const lines =
    judged?.statements.map(({ text }, index) => ({
      text,
      name: nameOf(index + 1),
    })) ?? options.map(({ text, id }) => ({ text, name: id }));
  return lines.flatMap(({ name }, index) => {
    const twin = lines[(twinOf(lines, index) ?? 0) - 1];
    return twin === undefined ? [] : [{ name, twin: twin.name }];
  });
}

/** Whether the author has something to finish before `found` is saved. */
export function isUnfinished({ question, isUndescribed }: Found): boolean {
  return (
    isUndescribed ||
    !isAnswered(question) ||
    twinsOf(question, String).length > 0
  );
}

/**
 * What a wrong answer to `found` costs of `wrongCosts`, if it costs anything:
 * the API takes a cost of no other kind that is pasted.
 */
export function costOf(
  { question, points }: Pick<Found, "question" | "points">,
  wrongCosts: string | undefined,
): string | undefined {
  const cost = wrongCosts?.trim();
  return points !== undefined && question.right.length === 1 && cost !== ""
    ? cost
    : undefined;
}

/**
 * What one answer to `found` gives once it is saved, where a wrong one costs
 * `wrongCosts`; not known while something of that is still to be entered.
 */
export function answersOf(
  found: Pick<Found, "question" | "points">,
  wrongCosts: string | undefined,
): Answers {
  const { question, points } = found;
  const given =
    points === undefined
      ? question.options.map((option) => option.points ?? "")
      : [points];
  const cost = costOf(found, wrongCosts) ?? "0";
  if (!isAnswered(question) || ![...given, cost].every(isPoints)) {
    return [];
  }
  const numbers = given.map(pointsOf);
  return [
    {
      least: points === undefined ? Math.min(...numbers) : -pointsOf(cost),
      most: Math.max(...numbers),
    },
  ];
}

/** The options of a question that state no points where others do. */
function withoutPoints({ options }: PlainQuestion): PlainQuestion["options"] {
  return options.filter(({ points = "" }) => !isPoints(points));
}

/** What is right of a question, or what its text leaves open of that. */
function RightNote({
  block: { unclear },
  question: { right, judged = { columns: [], statements: [] } },
}: Pick<Found, "block" | "question">): ReactNode {
  const { paste: words } = questionStrings.useStrings();
  const list = new Intl.ListFormat(useLanguage());
  const rights = judged.statements.map((statement) =>
    judged.columns.find(({ id }) => id === statement.right),
  );
  const open = rights.flatMap((column, index) =>
    column === undefined ? [String(index + 1)] : [],
  );
  if (right.length === 0 && open.length === rights.length) {
    return (
      <Highlight>
        {unclear === undefined ? words.noAnswer : words.unclearAnswer(unclear)}
      </Highlight>
    );
  }
  if (open.length > 0) {
    return (
      <Highlight>
        {words.unansweredStatements(list.format(open), open.length)}
      </Highlight>
    );
  }
  return rights.length === 0
    ? words.areRight(list.format(right), right.length)
    : words.rightOfStatements(
        rights.length,
        rights.map((column) => wordsOf(column?.text ?? "")).join(", "),
      );
}

/**
 * What is to be known of a question, with what its answers must give where
 * they give something else than its section asks for.
 */
export function FoundNote({
  block,
  isRepeated,
  question,
  isUndescribed,
  points,
  item,
  mustGive,
}: Found & { readonly mustGive?: string | undefined }): ReactNode {
  const { questionKinds } = useStrings().content;
  const { paste: words, statement } = questionStrings.useStrings();
  const list = new Intl.ListFormat(useLanguage());
  const { options, guide, explanation } = question;
  const lacking = points === undefined ? withoutPoints(question) : [];
  const given = options.filter((option) => !lacking.includes(option));
  const wanting = [
    ...(points === undefined && block.unclear !== undefined
      ? [words.unclearAnswer(block.unclear)]
      : []),
    ...(block.lettered === undefined
      ? []
      : [words.haveLetterTwice(list.format(block.lettered))]),
    ...lacking.map(({ id }) => words.lacksPoints(id)),
    ...twinsOf(question, statement).map(({ name, twin }) =>
      words.readsAs(name, twin),
    ),
    ...(isUndescribed ? [words.isUndescribed] : []),
    ...(isRepeated ? [words.isRepeated] : []),
    ...(mustGive === undefined ? [] : [words.scoresOtherwise(mustGive)]),
  ];
  return (
    <>
      {points === undefined ? (
        words.optionPoints(givenBy(given))
      ) : isEssay(question) ? (
        questionKinds.essay
      ) : (
        <RightNote block={block} question={question} />
      )}
      {guide === undefined ? null : words.withGuide}
      {explanation === undefined ? null : words.withExplanation}
      {wanting.map((each) => (
        <Fragment key={each}>
          <Dot />
          <Highlight>{each}</Highlight>
        </Fragment>
      ))}
      {block.leftOut.length === 0 ? null : <Dot />}
      <LeftOutNote leftOut={block.leftOut} />
      {item === undefined ? null : ` \u00b7 ${words.isSaved}`}
    </>
  );
}

/** A field of the points that a question or an option gives. */
function PointsField({
  label,
  value,
  isChecked,
  onChange,
}: {
  readonly label: string;
  readonly value: string;
  readonly isChecked: boolean;
  readonly onChange: (points: string) => void;
}): ReactNode {
  const { rules } = questionStrings.useStrings();
  return (
    <TextField
      label={label}
      inputMode="decimal"
      autoComplete="off"
      value={value}
      onChange={onChange}
      {...(isChecked && !isPoints(value) ? { errorMessage: rules.points } : {})}
    />
  );
}

/**
 * The fields of `found`: what its pictures show, its points, or those of the
 * options for which the text states none, and its right option, or the column
 * of each statement, where the text names none.
 */
function FoundFields({
  found: { words: known, block, question, points },
  language,
  entered: { pictures, rights, ownPoints },
  isChecked,
  onChange,
}: {
  readonly found: Found;
  readonly language: string;
  readonly entered: Entered;
  /** Whether each field refused says so. */
  readonly isChecked: boolean;
  readonly onChange: (changed: Partial<Entered>) => void;
}): ReactNode {
  const {
    paste: words,
    points: pointsLabel,
    rules,
  } = questionStrings.useStrings();
  const { options, right, judged = { columns: [], statements: [] } } = question;
  const chooseAt = (place: string) => (chosen: string) => {
    onChange({ rights: { ...rights, [place]: chosen || undefined } });
  };
  const enterAt = (place: string) => (typed: string) => {
    onChange({ ownPoints: { ...ownPoints, [place]: typed } });
  };
  const described = numbersOfPictures(question).flatMap((number) => {
    const { alt } = pictures[number] ?? {};
    return alt === undefined ? [] : [{ at: Number(number), alt }];
  });
  const descriptions = (
    <Descriptions
      pictures={described}
      language={language}
      isChecked={isChecked}
      onDescribe={({ at }, alt) => {
        onChange({ pictures: { ...pictures, [at]: { ...pictures[at], alt } } });
      }}
    />
  );
  if (points === undefined) {
    return (
      <>
        {descriptions}
        {withoutPoints(block.question).map(({ id }) => (
          <PointsField
            key={id}
            label={words.pointsFor(id)}
            value={ownPoints[placeOf(known, id)] ?? ""}
            isChecked={isChecked}
            onChange={enterAt(placeOf(known, id))}
          />
        ))}
      </>
    );
  }
  return (
    <>
      {descriptions}
      {judged.statements.map((statement, index) =>
        block.question.judged?.statements[index]?.right !== undefined ? null : (
          <RadioGroup
            key={statement.id}
            label={`${String(index + 1)}. ${wordsOf(statement.text)}`}
            language={language}
            isRow
            options={judged.columns.map(({ id, text }) => ({
              value: id,
              label: wordsOf(text),
              language,
            }))}
            value={statement.right}
            onChange={chooseAt(placeOf(known, statement.id))}
            {...(isChecked && statement.right === undefined
              ? { errorMessage: rules.statement }
              : {})}
          />
        ),
      )}
      {options.length === 0 || isAnswered(block.question) ? null : (
        <Select
          label={words.right}
          options={[
            { value: "", label: words.choose },
            ...options.map(({ id, text }) => ({
              value: id,
              label:
                block.question.labels === "none"
                  ? text
                  : `${id}. ${wordsOf(text)}`,
              language,
            })),
          ]}
          value={right[0] ?? ""}
          onChange={chooseAt(known)}
          {...(isChecked && right.length === 0
            ? { errorMessage: words.chooseRule }
            : {})}
        />
      )}
      <PointsField
        label={pointsLabel}
        value={points}
        isChecked={isChecked}
        onChange={enterAt(known)}
      />
    </>
  );
}

/**
 * The row of the question `found`, which shows it once opened. The first is
 * open, as an example, and so is each that the author has to finish.
 */
export function FoundRow({
  found,
  isFirst,
  language,
  entered,
  mustGive,
  fault,
  onChange,
}: {
  readonly found: Found;
  readonly isFirst: boolean;
  readonly language: string;
  readonly entered: Entered;
  /** What its answers must give in its section, where they do not. */
  readonly mustGive: string | undefined;
  /** That a press found something to correct: another object for each. */
  readonly fault: object | undefined;
  readonly onChange: (changed: Partial<Entered>) => void;
}): ReactNode {
  const { guideForMarkers } = useStrings();
  const { paste: words, explanation } = questionStrings.useStrings();
  const { number, block, question, item } = found;
  const { root = "", pictures } = entered;
  const isOpen = isFirst || isUnfinished(found);
  // The renderer of an item costs more than its row, and most stay closed.
  const [isShown, setIsShown] = useState(isOpen);
  const place = { root, path: "" };
  return (
    <Details
      label={words.numbered(number)}
      value={
        <span>
          <FoundNote {...found} mustGive={mustGive} />
        </span>
      }
      refusal={fault}
      isFilled={isOpen}
      layout="section"
      onOpen={() => setIsShown(true)}
    >
      {isShown ? (
        <div className="staff-shown">
          <TextShown
            markup={askedOf(block.question, pictures)}
            language={language}
            place={place}
            right={rightIn({ ...block.question, right: question.right })}
          />
          {[
            { name: guideForMarkers, text: question.guide },
            { name: explanation, text: question.explanation },
          ].map(({ name, text }) =>
            text === undefined ? null : (
              <section key={name} className="staff-section">
                <h3>{name}</h3>
                <TextShown
                  markup={paragraphsOf(text, pictures)}
                  language={language}
                  place={place}
                />
              </section>
            ),
          )}
        </div>
      ) : null}
      {item === undefined ? (
        <div
          role="group"
          aria-label={words.numbered(number)}
          className="staff-form"
        >
          <FoundFields
            found={found}
            language={language}
            entered={entered}
            isChecked={fault !== undefined}
            onChange={onChange}
          />
        </div>
      ) : null}
    </Details>
  );
}
