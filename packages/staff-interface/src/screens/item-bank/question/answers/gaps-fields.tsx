/** The gaps of a text, each with what is right in it. */
import type { ReactNode } from "react";

import { useFieldIds } from "../../../../components/field-parts.tsx";
import { Button, Checkbox, Select } from "../../../../components/index.ts";
import { Details } from "../../../../forms/form.tsx";
import { questionStrings } from "../../../../locales/question/strings.ts";
import { isBlank, placesOf, wordsOf } from "../words.ts";
import { type DraftGap, MAX_OPTIONS, written } from "./asked.ts";
import { Bank, BankRows, RightWord } from "./bank-fields.tsx";
import type { AnswersProps, RowsProps } from "./fields.tsx";
import {
  dashesOf,
  gapFaults,
  gapOf,
  namesInGaps,
  placeInGap,
  rightOf,
  withChoice,
  withGap,
} from "./gaps.ts";
import { RightLines } from "./right-lines.tsx";
import { PointsFor, Shown } from "./rows.tsx";
import { TypedAnswer } from "./typed-fields.tsx";

/** How candidates fill the gaps of `draft`. */
export function GapsFilled({
  draft: { gaps },
  onChange,
}: AnswersProps): ReactNode {
  const { filled } = questionStrings.useStrings();
  return (
    <>
      <Select
        label={filled.label}
        options={[
          { value: "from_list", label: filled.fromList },
          { value: "from_bank", label: filled.fromBank },
          { value: "typed", label: filled.typed },
        ]}
        value={gaps.filled}
        onChange={(chosen) => {
          onChange({ gaps: { ...gaps, filled: chosen } });
        }}
      />
      {gaps.filled === "typed" ? (
        <Checkbox
          label={filled.dashes}
          description={filled.dashesDescription}
          isSelected={gaps.hasDashes}
          onChange={(hasDashes) => {
            onChange({ gaps: { ...gaps, hasDashes } });
          }}
        />
      ) : null}
    </>
  );
}

/** What is right in the gap `id` of `draft`. */
function Gap({
  id,
  draft: { gaps, language, spent = [] },
  place,
  faults,
  onChange,
}: AnswersProps & { readonly id: string }): ReactNode {
  const words = questionStrings.useStrings();
  const gap = gapOf(gaps, id);
  const at = placeInGap(place, id);
  const change = (changed: Partial<DraftGap>) => {
    onChange({ gaps: withGap(gaps, id, changed) });
  };
  switch (gaps.filled) {
    case "from_list":
      return (
        <>
          <RightLines
            title={words.choices}
            description={words.choicesDescription}
            all="choices"
            name="choice"
            place={at}
            lines={gap.choices}
            language={language}
            faults={faults}
            least={2}
            most={MAX_OPTIONS}
            label={words.column}
            addLabel={words.addColumn}
            isOne
            rights={[gap.right]}
            rightLabel={words.isRightChoice}
            onRight={(right) => {
              change({ right });
            }}
            onChange={(choices) => {
              change({ choices });
            }}
            onAdd={() => {
              change(withChoice(gap, spent));
            }}
          />
          <Shown
            label={words.shown}
            lines={gap.choices}
            shown={gap.shown}
            onOrder={(shown) => {
              change({ shown });
            }}
          />
        </>
      );
    case "from_bank":
      return (
        <div id={at("word")}>
          <RightWord
            label={words.rightWord}
            bank={gaps.bank}
            value={gap.word}
            onChange={(word) => {
              change({ word });
            }}
            {...faults.at(at("word"))}
          />
        </div>
      );
    case "typed":
      return (
        <TypedAnswer
          typed={gap}
          language={language}
          place={at}
          faults={faults}
          onChange={change}
        />
      );
  }
}

/** The gaps of `draft`, in the order of its text. */
export function Gaps(props: AnswersProps): ReactNode {
  const words = questionStrings.useStrings();
  const ids = useFieldIds();
  const { draft, place, faults, onChange, onUnmark, rowRef } = props;
  const { gaps, text, language, spent = [] } = draft;
  const places = placesOf(text, "gap").map(({ id }) => id);
  /** What the gap `id` is filled with, in few words. */
  const summary = (id: string) => {
    const [fault] = gapFaults(gaps, id, place);
    return fault === undefined
      ? {
          value: {
            from_list: words.choicesOf(written(gapOf(gaps, id).choices).length),
            from_bank: words.fromBank,
            typed: gaps.hasDashes
              ? words.typedWithDashes(dashesOf(gapOf(gaps, id)))
              : words.typedIn,
          }[gaps.filled],
        }
      : {
          value:
            fault.kind === "choices" ? words.needsChoice : words.needsAnswer,
          isLacking: true,
        };
  };
  return (
    <>
      {gaps.filled === "from_bank" ? (
        <Bank
          bank={gaps.bank}
          taken={[...namesInGaps(gaps), ...places, ...spent]}
          description={words.bankDescription}
          language={language}
          place={place}
          faults={faults}
          onChange={(bank) => {
            onChange({ gaps: { ...gaps, bank } });
          }}
        />
      ) : null}
      {places.length === 0 ? null : (
        <div role="group" aria-labelledby={ids.control}>
          <span id={ids.control} className="provatia-field-label">
            {words.gaps}
          </span>
          {places.map((id, index) => {
            const right = rightOf(gaps, id);
            const name = isBlank(right)
              ? words.gap
              : wordsOf(right) || words.picture;
            return (
              <div key={id} ref={rowRef} id={place(`gap-${id}`)}>
                <Details
                  label={`${String(index + 1)} \u00b7 ${name}`}
                  refusal={undefined}
                  {...summary(id)}
                >
                  <Gap {...props} id={id} />
                  <div>
                    <Button
                      variant="text"
                      onPress={() => {
                        onUnmark(id);
                      }}
                    >
                      {words.unmakeGap}
                    </Button>
                  </div>
                </Details>
              </div>
            );
          })}
        </div>
      )}
    </>
  );
}

/** The order and the use of the words of `draft`, and its points. */
export function GapRows(props: RowsProps): ReactNode {
  const {
    draft: { gaps },
    onChange,
  } = props;
  return (
    <>
      {gaps.filled === "from_bank" ? (
        <BankRows
          bank={gaps.bank}
          onChange={(bank) => {
            onChange({ gaps: { ...gaps, bank } });
          }}
        />
      ) : null}
      <PointsFor {...props} />
    </>
  );
}
