/**
 * A question that was read of a pasted text: what is to be known of it before
 * it is saved, and the fields of what the text left open.
 */
import { Fragment, type ReactNode } from "react";

import { Highlight, Select, TextField } from "../../../../components/index.ts";
import { questionStrings } from "../../../../locales/question/strings.ts";
import { isPoints, twinOf } from "../answers/asked.ts";
import { bestOf, type PlainQuestion } from "./plain-question.ts";
import type { Block, LeftOut } from "./reading.ts";

/** What is entered of the questions, each known by its words. */
export interface Entered {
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
  /** Its words, by which it is known however the text around it changes. */
  readonly words: string;
  readonly block: Extract<Block, { kind: "question" }>;
  /** It, with what was entered here where the text leaves it open. */
  readonly question: PlainQuestion;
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
  { rights, points, ownPoints, saved }: Entered,
): readonly Found[] {
  const found = new Map<string, Found>();
  for (const block of blocks) {
    if (block.kind === "question") {
      const { text, options, right, explanation } = block.question;
      const words = JSON.stringify([text, options.map((each) => each.text)]);
      const scored = options.map((option) => ({
        ...option,
        points: option.points ?? ownPoints[placeOf(words, option.id)],
      }));
      const isByOption = options.some((each) => each.points !== undefined);
      found.set(words, {
        words,
        block,
        question: isByOption
          ? { text, options: scored, right: bestOf(scored), explanation }
          : { text, options, right: right ?? rights[words], explanation },
        points: isByOption ? undefined : (ownPoints[words] ?? points),
        item: saved[words],
      });
    }
  }
  return [...found.values()];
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

/** What the options of `question` give, and which of them state no points. */
function OptionPointsNote({ options }: PlainQuestion): ReactNode {
  const { paste: words } = questionStrings.useStrings();
  const states = ({ points = "" }) => isPoints(points);
  return (
    <>
      {words.optionPoints(
        options
          .filter(states)
          .map(({ id, points = "" }) => `${id} ${points}`)
          .join(", "),
      )}
      {options.map((option) =>
        states(option) ? null : (
          <Fragment key={option.id}>
            {" \u00b7 "}
            <Highlight>{words.lacksPoints(option.id)}</Highlight>
          </Fragment>
        ),
      )}
    </>
  );
}

/** What is to be known of the question `found`. */
export function FoundNote({ block, question, points, item }: Found): ReactNode {
  const { paste: words } = questionStrings.useStrings();
  const { options, right } = question;
  const chosen = options.find(({ id }) => id === right);
  return (
    <>
      {words.options(options.length)}
      {" \u00b7 "}
      {points === undefined ? (
        <OptionPointsNote {...question} />
      ) : chosen === undefined ? (
        <Highlight>{words.noAnswer}</Highlight>
      ) : (
        words.isRight(chosen.id, chosen.text)
      )}
      {options.map(({ id }, index) => {
        const twin = options[(twinOf(options, index) ?? 0) - 1];
        return twin === undefined ? null : (
          <Fragment key={id}>
            {" \u00b7 "}
            <Highlight>{words.readsAs(id, twin.id)}</Highlight>
          </Fragment>
        );
      })}
      {block.leftOut.length === 0 ? null : " \u00b7 "}
      <LeftOutNote leftOut={block.leftOut} />
      {item === undefined ? null : ` \u00b7 ${words.isSaved}`}
    </>
  );
}

/** The field, in the row of a question, of the points that `of` gives. */
function RowPoints({
  of,
  description,
  value,
  isChecked,
  onChange,
}: {
  readonly of: string;
  readonly description: string;
  readonly value: string;
  readonly isChecked: boolean;
  readonly onChange: (points: string) => void;
}): ReactNode {
  const { paste: words, rules } = questionStrings.useStrings();
  return (
    <div className="staff-question-worth">
      <TextField
        label={words.pointsOf(of)}
        isLabelHidden
        description={description}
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
 * The fields of `found`: its points, or those of the options for which the
 * text states none, and its right option where the text names none.
 */
export function FoundFields({
  found: { words: known, block, question, points },
  entered: { rights, ownPoints },
  isChecked,
  onChange,
}: {
  readonly found: Found;
  readonly entered: Entered;
  /** Whether each field refused says so. */
  readonly isChecked: boolean;
  readonly onChange: (changed: Partial<Entered>) => void;
}): ReactNode {
  const { paste: words, points: pointsLabel } = questionStrings.useStrings();
  const { text, options, right } = question;
  const enterAt = (place: string) => (typed: string) => {
    onChange({ ownPoints: { ...ownPoints, [place]: typed } });
  };
  if (points === undefined) {
    return block.question.options.map((option) =>
      option.points !== undefined ? null : (
        <RowPoints
          key={option.id}
          of={`${option.id}. ${option.text}`}
          description={words.pointsFor(option.id)}
          value={ownPoints[placeOf(known, option.id)] ?? ""}
          isChecked={isChecked}
          onChange={enterAt(placeOf(known, option.id))}
        />
      ),
    );
  }
  return (
    <>
      {block.question.right !== undefined ? null : (
        <Select
          label={words.rightOf(text)}
          isLabelHidden
          options={[
            { value: "", label: words.choose },
            ...options.map((option) => ({
              value: option.id,
              label: `${option.id}. ${option.text}`,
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
      <RowPoints
        of={text}
        description={pointsLabel}
        value={points}
        isChecked={isChecked}
        onChange={enterAt(known)}
      />
    </>
  );
}
