/**
 * What the answers of several kinds are given beside their fields, each
 * behind its name and its value.
 */
import { directionOf } from "@provatia/player-components/direction";
import { Fragment, type ReactNode } from "react";

import {
  Checkbox,
  OrderedList,
  RadioGroup,
  TextField,
  withMoved,
} from "../../../../components/index.ts";
import { Details } from "../../../../forms/form.tsx";
import { useStrings } from "../../../../locales/localization.tsx";
import { questionStrings } from "../../../../locales/part-strings.ts";
import { Said } from "../said.tsx";
import { markedPlacesOf, nameOf } from "../words.ts";
import {
  type DraftChoose,
  type DraftColumn,
  type DraftOption,
  inOrder,
  isForEach,
  isPoints,
  mayCost,
  pointsForIn,
  pointsOf,
  takesAway,
} from "./asked.ts";
import { choosesNoMoreThanRight, isStated } from "./choose.ts";
import type { RowsProps } from "./props.ts";
import { Range } from "./range.tsx";

/** The points of `draft`, or of each of its gaps. */
export function PointsField({
  draft,
  place,
  faults,
  onChange,
}: RowsProps): ReactNode {
  const words = questionStrings.useStrings();
  const { kind, text, points } = draft;
  const ofGaps = kind === "gaps" && isForEach(draft);
  const gaps = ofGaps ? markedPlacesOf(text, "gap").length : 0;
  return (
    <div id={place("points")} className="staff-question-worth">
      <TextField
        label={ofGaps ? words.pointsOfGap : words.points}
        {...(gaps > 0 && isPoints(points)
          ? { description: words.inAll(gaps * pointsOf(points)) }
          : {})}
        inputMode="decimal"
        autoComplete="off"
        value={points}
        onChange={(typed) => onChange({ points: typed })}
        {...faults.at(place("points"))}
      />
    </div>
  );
}

/** What a wrong answer costs, or what each option gives. */
export function WrongAnswers({
  draft,
  isScored,
  place,
  faults,
  onChange,
}: RowsProps): ReactNode {
  const words = questionStrings.useStrings();
  const { kind, hasOptionPoints, wrongCosts } = draft;
  const isCosting = mayCost(draft) && wrongCosts.trim() !== "";
  return !isScored ? null : (
    <Details
      label={words.wrongAnswers}
      value={
        isCosting
          ? words.cost(wrongCosts.trim())
          : kind === "one_answer" && hasOptionPoints
            ? words.optionsGive
            : words.costNothing
      }
      refusal={undefined}
    >
      {mayCost(draft) ? (
        <div id={place("wrongCosts")}>
          <TextField
            label={words.wrongCosts}
            description={words.emptyForNone}
            inputMode="decimal"
            autoComplete="off"
            value={wrongCosts}
            onChange={(typed) => onChange({ wrongCosts: typed })}
            {...faults.at(place("wrongCosts"))}
          />
        </div>
      ) : null}
      {kind === "one_answer" ? (
        <Checkbox
          label={words.optionPoints}
          description={words.optionPointsDescription}
          isSelected={hasOptionPoints}
          onChange={(isSelected) => {
            onChange({
              hasOptionPoints: isSelected,
              // The points as they were, to change where one gives others.
              options: draft.options.map((option) => ({
                ...option,
                points:
                  option.points === undefined || option.points === ""
                    ? option.id === draft.right
                      ? draft.points
                      : "0"
                    : option.points,
              })),
            });
          }}
        />
      ) : null}
    </Details>
  );
}

/** What the points are given for, where several answers may be right. */
export function PointsForField({
  draft,
  isScored,
  onChange,
}: RowsProps): ReactNode {
  const { kind } = draft;
  const words = questionStrings.useStrings();
  const options = [
    {
      value: "all",
      label: kind === "parts" ? words.forAllParts : words.forAll,
    },
    {
      value: "each",
      label:
        {
          statements: words.forEachStatement,
          pairs: words.forEachPair,
          gaps: words.forEachGap,
          labels: words.forEachPlace,
          parts: words.forEachPart,
        }[kind as string] ?? words.forEach,
      ...(takesAway(draft) ? { description: words.forEachDescription } : {}),
    },
    ...(takesAway(draft)
      ? [
          {
            value: "each_right",
            label: words.forEachRight,
            description: words.forEachRightDescription,
          } as const,
        ]
      : []),
  ] as const;
  const value = pointsForIn(draft);
  return !isScored ? null : (
    <Details
      label={words.pointsFor}
      value={options.find((option) => option.value === value)?.label ?? ""}
      refusal={undefined}
    >
      <RadioGroup
        label={words.pointsFor}
        options={options}
        value={value}
        onChange={(chosen) => onChange({ pointsFor: chosen })}
      />
    </Details>
  );
}

/** How many are chosen, in few words. */
function useChosen({ least, greatest }: DraftChoose): string {
  const words = questionStrings.useStrings();
  return isStated({ least, greatest, text: "" })
    ? words.chosen(least.trim(), greatest.trim())
    : words.anyNumber;
}

/** How many a candidate chooses. */
export function Choose({
  draft,
  place,
  faults,
  onChange,
}: RowsProps): ReactNode {
  const { choose, language } = draft;
  const isOfRight = choosesNoMoreThanRight(draft);
  const words = questionStrings.useStrings();
  const chosen = useChosen(choose);
  const change = (changed: Partial<DraftChoose>) => {
    onChange({ choose: { ...choose, ...changed } });
  };
  return (
    <Details
      label={words.choose}
      value={isOfRight ? words.chosenOfRight : chosen}
      refusal={undefined}
    >
      <Range
        id={place("choose")}
        label={words.choose}
        ends={[
          {
            label: words.chooseLeast,
            value: choose.least,
            onChange: (least) => change({ least }),
          },
          ...(isOfRight
            ? []
            : [
                {
                  label: words.chooseGreatest,
                  value: choose.greatest,
                  onChange: (greatest: string) => change({ greatest }),
                },
              ]),
        ]}
        description={
          isOfRight ? words.forEachRightDescription : words.chooseDescription
        }
        {...faults.at(place("choose"))}
      />
      {isOfRight || isStated(choose) ? (
        <div id={place("choose-text")}>
          <TextField
            label={words.chooseText}
            description={words.chooseTextDescription}
            autoComplete="off"
            lang={language}
            dir={directionOf(language)}
            value={choose.text}
            onChange={(text) => change({ text })}
            {...faults.at(place("choose-text"))}
          />
        </div>
      ) : null}
    </Details>
  );
}

/**
 * The order `shown`, in which candidates find those of `lines` that are
 * written, and which `onOrder` changes.
 */
export function Shown({
  label,
  language,
  lines,
  shown,
  onOrder,
}: {
  readonly label: string;
  /** The language of `lines`. */
  readonly language: string;
  readonly lines: readonly DraftOption[];
  readonly shown: readonly string[];
  readonly onOrder: (shown: readonly string[]) => void;
}): ReactNode {
  const { order } = useStrings();
  const words = questionStrings.useStrings();
  const said = ({ text }: DraftOption) => (
    <Said words={nameOf(text)} language={language} />
  );
  const found = inOrder(lines, shown);
  /** Where in `shown`, which has the empty ones too, one that is found is. */
  const placeOf = (index: number) => shown.indexOf(found[index]?.id ?? "");
  return (
    <Details
      label={label}
      value={
        found.length === 0
          ? words.none
          : found.map((line, index) => (
              <Fragment key={line.id}>
                {index === 0 ? null : " \u00b7 "}
                {said(line)}
              </Fragment>
            ))
      }
      refusal={undefined}
    >
      <OrderedList
        label={label}
        items={found}
        itemKey={({ id }) => id}
        itemName={({ text }) => nameOf(text) || words.picture}
        moveUpLabel={order.moveUp}
        moveDownLabel={order.moveDown}
        movedText={order.movedTo}
        onMove={(from, to) => {
          onOrder(withMoved(shown, placeOf(from), placeOf(to)));
        }}
      >
        {(line) => <p>{said(line)}</p>}
      </OrderedList>
    </Details>
  );
}

/** How often each of `lines` is used, which `label` says. */
export function Used({
  label,
  lines,
  onChange,
}: {
  readonly label: string;
  readonly lines: readonly DraftColumn[];
  readonly onChange: (lines: readonly DraftColumn[]) => void;
}): ReactNode {
  const words = questionStrings.useStrings();
  const options = [
    { value: "once", label: words.usedOnce },
    { value: "often", label: words.usedOften },
  ] as const;
  const value = lines.every(({ takes }) => takes === 1)
    ? "once"
    : lines.every(({ takes }) => takes === undefined)
      ? "often"
      : undefined;
  return (
    <Details
      label={label}
      value={
        options.find((option) => option.value === value)?.label ??
        words.usedVariously
      }
      refusal={undefined}
    >
      <RadioGroup
        label={label}
        options={options}
        value={value}
        onChange={(chosen) => {
          onChange(
            lines.map(({ id, text }) => ({
              id,
              text,
              ...(chosen === "once" ? { takes: 1 } : {}),
            })),
          );
        }}
      />
    </Details>
  );
}
