/**
 * A question that was read of a pasted text: as candidates will see it, with
 * what is to be known of it before it is saved, and the fields of what the
 * text left open.
 */
import { Fragment, type ReactNode, useState } from "react";

import { Highlight, Select, TextField } from "../../../../components/index.ts";
import { Details } from "../../../../forms/form.tsx";
import { useStrings } from "../../../../locales/localization.tsx";
import { questionStrings } from "../../../../locales/part-strings.ts";
import { isPoints, twinOf } from "../answers/asked.ts";
import { TextShown } from "../shown.tsx";
import { Descriptions } from "../text/pictures.tsx";
import {
  askedOf,
  bestOf,
  isAnswered,
  isEssay,
  nameOf,
  paragraphsOf,
  type Pictures,
  picturesOf,
  type PlainQuestion,
} from "./plain-question.ts";
import type { Block, LeftOut } from "./reading.ts";

/** What is entered of the questions, each known by its words. */
export interface Entered {
  /** The root of their pictures, once one is stored. */
  readonly root?: string;
  readonly pictures: Pictures;
  /** The points each gives that has none in `ownPoints`. */
  readonly points: string;
  /** Those of one question, or of an option by its question and its letter. */
  readonly ownPoints: Readonly<Record<string, string>>;
  /** The right options chosen here. */
  readonly rights: Readonly<Record<string, string | undefined>>;
  /** The items of the questions saved. */
  readonly saved: Readonly<Record<string, string>>;
}

/** A question that was read, and what is known of it here. */
export interface Found {
  /** Its number in the text, or its place where not each has its own. */
  readonly number: number;
  /** Its words, by which it is known however the text around it changes. */
  readonly words: string;
  /** What its text says, or else what a picture of it shows. */
  readonly name: string;
  readonly block: Extract<Block, { kind: "question" }>;
  /** Whether the text holds it more than once. */
  readonly isRepeated: boolean;
  /** It, with what was entered here where the text leaves it open. */
  readonly question: PlainQuestion;
  /** Whether nobody has said yet what one of its pictures shows. */
  readonly isUndescribed: boolean;
  /** What it gives, unless each of its options gives points of its own. */
  readonly points: string | undefined;
  /** The item it is saved as, if it is. */
  readonly item: string | undefined;
}

/** Where the points of the option `id` of a question are entered. */
function placeOf(words: string, id: string): string {
  return `${words} ${id}`;
}

/** The questions of `blocks`, one of each that is there twice. */
export function foundOf(
  blocks: readonly Block[],
  { pictures, rights, points, ownPoints, saved }: Entered,
): readonly Found[] {
  const found = new Map<string, Omit<Found, "number">>();
  for (const block of blocks) {
    if (block.kind === "question") {
      const { text, options, right } = block.question;
      const words = JSON.stringify([text, options.map((each) => each.text)]);
      const scored = options.map((option) => ({
        ...option,
        points: option.points ?? ownPoints[placeOf(words, option.id)],
      }));
      const isByOption = options.some((each) => each.points !== undefined);
      found.set(words, {
        words,
        name: nameOf(block.question, pictures),
        block,
        isRepeated: found.has(words),
        question: isByOption
          ? { ...block.question, options: scored, right: bestOf(scored) }
          : { ...block.question, right: right ?? rights[words] },
        isUndescribed: picturesOf(block.question).some(
          (number) => pictures[number]?.alt === null,
        ),
        points: isByOption ? undefined : (ownPoints[words] ?? points),
        item: saved[words],
      });
    }
  }
  const all = [...found.values()];
  const numbers = all.flatMap(({ block: { number = [] } }) => number);
  const areNumbered = new Set(numbers).size === all.length;
  return all.map((each, index) => ({
    ...each,
    number: (areNumbered ? numbers[index] : undefined) ?? index + 1,
  }));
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
      {index === 0 ? null : " \u00b7 "}
      <Highlight>{words.leftOut[kind]}</Highlight>
    </span>
  ));
}

/** Each option that reads the same as one before it, and that one. */
export function twinsOf({
  options,
}: PlainQuestion): readonly { readonly id: string; readonly twin: string }[] {
  return options.flatMap(({ id }, index) => {
    const twin = options[(twinOf(options, index) ?? 0) - 1];
    return twin === undefined ? [] : [{ id, twin: twin.id }];
  });
}

/** Whether the author has something to finish before `found` is saved. */
export function isUnfinished({ question, isUndescribed }: Found): boolean {
  return isUndescribed || !isAnswered(question) || twinsOf(question).length > 0;
}

/** The options of a question that state no points where others do. */
function withoutPoints({ options }: PlainQuestion): PlainQuestion["options"] {
  return options.filter(({ points = "" }) => !isPoints(points));
}

/** What is to be known of the question `found`. */
export function FoundNote({
  block,
  isRepeated,
  question,
  isUndescribed,
  points,
  item,
}: Found): ReactNode {
  const { questionKinds } = useStrings().content;
  const { paste: words } = questionStrings.useStrings();
  const { options, right, guide, explanation } = question;
  const lacking = points === undefined ? withoutPoints(question) : [];
  const given = options.filter((option) => !lacking.includes(option));
  const wanting = [
    ...lacking.map(({ id }) => words.lacksPoints(id)),
    ...twinsOf(question).map(({ id, twin }) => words.readsAs(id, twin)),
    ...(isUndescribed ? [words.isUndescribed] : []),
    ...(isRepeated ? [words.isRepeated] : []),
  ];
  return (
    <>
      {points === undefined ? (
        words.optionPoints(
          given.map((each) => `${each.id} ${each.points ?? ""}`).join(", "),
        )
      ) : isEssay(question) ? (
        questionKinds.essay
      ) : right === undefined ? (
        <Highlight>
          {block.unclear === undefined
            ? words.noAnswer
            : words.unclearAnswer(block.unclear)}
        </Highlight>
      ) : (
        words.isRight(right)
      )}
      {guide === undefined ? null : words.withGuide}
      {explanation === undefined ? null : words.withExplanation}
      {wanting.map((each) => (
        <Fragment key={each}>
          {" \u00b7 "}
          <Highlight>{each}</Highlight>
        </Fragment>
      ))}
      {block.leftOut.length === 0 ? null : " \u00b7 "}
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
    <div className="staff-question-worth">
      <TextField
        label={label}
        inputMode="decimal"
        autoComplete="off"
        value={value}
        onChange={onChange}
        {...(isChecked && !isPoints(value)
          ? { errorMessage: rules.points }
          : {})}
      />
    </div>
  );
}

/**
 * The fields of `found`: what its pictures show, its points, or those of the
 * options for which the text states none, and its right option where the text
 * names none.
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
  const { paste: words, points: pointsLabel } = questionStrings.useStrings();
  const { options, right } = question;
  const enterAt = (place: string) => (typed: string) => {
    onChange({ ownPoints: { ...ownPoints, [place]: typed } });
  };
  const described = picturesOf(question).flatMap((number) => {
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
      {isAnswered(block.question) ? null : (
        <Select
          label={words.right}
          options={[
            { value: "", label: words.choose },
            ...options.map(({ id, text }) => ({
              value: id,
              label: `${id}. ${text}`,
            })),
          ]}
          value={right ?? ""}
          onChange={(chosen) => {
            onChange({
              rights: {
                ...rights,
                [known]: chosen === "" ? undefined : chosen,
              },
            });
          }}
          {...(isChecked && right === undefined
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
  fault,
  onChange,
}: {
  readonly found: Found;
  readonly isFirst: boolean;
  readonly language: string;
  readonly entered: Entered;
  /** That a press found something to correct: another object for each. */
  readonly fault: object | undefined;
  readonly onChange: (changed: Partial<Entered>) => void;
}): ReactNode {
  const { paste: words, guide, explanation } = questionStrings.useStrings();
  const { number, question, item } = found;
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
          <FoundNote {...found} />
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
            markup={askedOf(question, pictures)}
            language={language}
            place={place}
            right={question.right}
          />
          {[
            { name: guide, text: question.guide },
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
