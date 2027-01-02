/**
 * The mark of a response: a button for each mark it may be given, the same
 * by a key, and one more press, which records it. A mark given before stands
 * in the form, and that press changes it, or keeps it as it is. A comment
 * waits until it is asked for.
 */
import type {
  Mark,
  OutcomeToMark,
  RecordedMark,
  TakenResponse,
} from "@provatia/platform-client";
import { type ReactNode, useId, useState } from "react";

import { type Read, useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import { Button, TextField } from "../../../components/index.ts";
import { useDrafts } from "../../../forms/draft-store.tsx";
import { useSentDraft } from "../../../forms/drafts.tsx";
import { Details } from "../../../forms/form.tsx";
import { useKeys, useKeysSetting } from "../../../keys.ts";
import { numberKeys } from "../../../forms/number-keys.ts";
import { enteredPoints } from "../../../language/entered-number.ts";
import type { Language } from "../../../locales/locale.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/part-strings.ts";
import { SavedForm } from "../saved-form.tsx";
import { useWrittenMark } from "./last-mark.tsx";
import { afterKey, wholeMarks } from "./mark.ts";

/** The lines a comment starts with. */
const COMMENT_LINES = 3;

/** How many marks fit beside one another on the narrowest screen. */
const MARKS_IN_ROW = 6;

/** The columns of `count` marks, in rows as even as they can be. */
function marksColumns(count: number): number {
  return count < MARKS_IN_ROW
    ? MARKS_IN_ROW
    : Math.ceil(count / Math.ceil(count / MARKS_IN_ROW));
}

/** The type and the range of the values of `outcome`. */
function shownRange(
  { base_type: type, minimum, maximum }: OutcomeToMark,
  language: Language,
  strings: ExaminationsStrings,
): string {
  const words =
    strings.marking.ranges[type === "integer" ? "integer" : "float"];
  const number = new Intl.NumberFormat(language);
  return minimum === undefined
    ? maximum === undefined
      ? words.any
      : words.atMost(number.format(maximum))
    : maximum === undefined
      ? words.atLeast(number.format(minimum))
      : words.between(number.format(minimum), number.format(maximum));
}

/** Whether whole marks alone are given to `outcome`, each by its button. */
function isGivenByButtons(outcome: OutcomeToMark): boolean {
  return outcome.base_type === "integer" && wholeMarks(outcome).length > 0;
}

/** What is entered of a mark, in place of what was given before. */
interface EnteredMark {
  /** The value of each outcome, by its identifier. */
  readonly values: Readonly<Record<string, string>>;
  /** What {@link rangesOf} gave as the values were entered. */
  readonly ranges?: string;
  readonly comment?: string;
}

/** The range of each of `outcomes`, by which a change of one is seen. */
function rangesOf(outcomes: readonly OutcomeToMark[]): string {
  return JSON.stringify(
    outcomes.map(({ identifier, minimum, maximum }) => [
      identifier,
      minimum,
      maximum,
    ]),
  );
}

/** The values of `entered`, unless the points have changed since to `ranges`. */
function valuesIn(ranges: string, entered: EnteredMark): EnteredMark["values"] {
  return entered.ranges === ranges ? entered.values : {};
}

/** A mark of which nothing is entered. */
const NO_MARK: EnteredMark = { values: {} };

/** The key under which the mark of `response` is kept while it is entered. */
export function markDraft(response: string): string {
  return `mark ${response}`;
}

/**
 * The form that records a mark of `taken`, or changes the one its marker gave
 * it, which `onRecorded` is told.
 */
export function MarkForm({
  taken,
  read,
  onRecorded,
  onKept,
}: {
  readonly taken: TakenResponse;
  /** What `taken` was read as. */
  readonly read: Read;
  readonly onRecorded: (mark: string) => void;
  /** Called once the marker leaves the mark they gave as it is. */
  readonly onKept: () => void;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.marking;
  const language = useLanguage();
  const recording = useOperation();
  const [, setKeysOn] = useKeysSetting();
  const drafts = useDrafts();
  const draft = markDraft(taken.id);
  const {
    draft: entered,
    setDraft: setMark,
    isSaving,
    save,
  } = useSentDraft(draft, NO_MARK);
  const id = useId();
  const [isRecorded, setIsRecorded] = useState(false);
  const [active, setActive] = useState(0);
  const { outcomes, own_mark: own } = taken;
  const ranges = rangesOf(outcomes);
  const values = valuesIn(ranges, entered);
  const written = useWrittenMark();
  const before = (...of: readonly OutcomeToMark[]) =>
    written(
      own?.values ?? {},
      of.map(({ identifier }) => identifier),
    );
  const isAlone = outcomes.length === 1;
  const rules = {
    mark_stands: words.markStands,
    "/comment": words.commentRule,
    ...Object.fromEntries(
      outcomes.map((outcome) => [
        `/values/${outcome.identifier}`,
        isGivenByButtons(outcome) ? words.valueRule : words.typedValueRule,
      ]),
    ),
  };
  const valueOf = (outcome: OutcomeToMark) =>
    values[outcome.identifier] ?? before(outcome);
  const comment = entered.comment ?? own?.comment ?? "";
  const give = (outcome: OutcomeToMark, value: string) => {
    setActive(outcomes.indexOf(outcome));
    setMark((before) => ({
      ...before,
      ranges,
      values: { ...valuesIn(ranges, before), [outcome.identifier]: value },
    }));
  };
  const given = outcomes.map(valueOf).join(" + ");
  const isWhole = outcomes.every((outcome) => valueOf(outcome) !== "");
  const isOtherMark = outcomes.some(
    (outcome) =>
      enteredPoints(valueOf(outcome)) !== own?.values[outcome.identifier],
  );
  const isKept = !isOtherMark && comment === (own?.comment ?? "");

  const record = async () => {
    const body = {
      values: Object.fromEntries(
        outcomes.map((outcome) => [
          outcome.identifier,
          enteredPoints(valueOf(outcome)),
        ]),
      ),
      ...(comment.trim() === "" ? {} : { comment }),
    };
    const path = `/v1/responses/${taken.id}`;
    const recorded = await (own === undefined
      ? recording.send<RecordedMark>("POST", `${path}/marks`, { body })
      : recording.send<Mark>("PUT", `${path}/own-mark`, {
          body,
          changes: read,
        }));
    if (recorded !== undefined) {
      setIsRecorded(true);
      onRecorded(given);
    }
    return recorded !== undefined;
  };
  // Once it is recorded, the next response is on its way.
  const isClosed = isSaving || isRecorded;
  const leave = () => {
    drafts.discard(draft);
    onKept();
  };
  const submit = () => {
    if (isClosed) {
      return;
    }
    if (isKept) {
      leave();
    } else {
      save(record);
    }
  };
  const areKeysOn = useKeys((key) => {
    const outcome = outcomes[active];
    if (outcome === undefined || isClosed) {
      return false;
    }
    if (key === "Enter") {
      const empty = outcomes.findIndex((each) => valueOf(each) === "");
      if (empty === -1) {
        submit();
      } else {
        setActive(empty);
      }
      return true;
    }
    // The first digit starts a mark in place of the one given before.
    const typed = afterKey(outcome, values[outcome.identifier] ?? "", key);
    if (typed !== undefined) {
      give(outcome, typed);
    }
    return typed !== undefined;
  });

  return (
    <SavedForm
      layout="column"
      operation={recording}
      rules={rules}
      isSaving={isClosed}
      onSubmit={submit}
      buttons={
        <>
          <div className="staff-actions">
            <Button
              variant="primary"
              type="submit"
              {...(areKeysOn ? { shortcut: "Enter" } : {})}
            >
              {!isWhole
                ? words.record
                : own === undefined
                  ? words.recordMark(given)
                  : isKept
                    ? words.keepMark(given)
                    : isOtherMark
                      ? words.changeMark(before(...outcomes), given)
                      : words.saveComment}
            </Button>
            {own === undefined || isKept ? null : (
              <Button variant="text" onPress={leave}>
                {words.keepMark(before(...outcomes))}
              </Button>
            )}
          </div>
          <p className="staff-keys">
            {areKeysOn ? words.keysOn : null}{" "}
            <Button variant="text" onPress={() => setKeysOn(!areKeysOn)}>
              {areKeysOn ? words.turnKeysOff : words.turnKeysOn}
            </Button>
          </p>
        </>
      }
    >
      {outcomes.map((outcome, index) => {
        const { identifier } = outcome;
        const value = valueOf(outcome);
        const marks = wholeMarks(outcome);
        const pointer = `/values/${identifier}`;
        const refused = errorAt(recording.refusal, rules, pointer);
        const name = isAlone ? words.yourMark : (outcome.label ?? identifier);
        // Beside others, its marks stand under its name. A field has its own.
        const isNamed = !isAlone && marks.length > 0;
        const nameId = `${id}-name-${String(index)}`;
        // Whole marks alone are given by their buttons, whose group then
        // says why the mark was refused, and takes the focus for it.
        const isButtonsAlone = isGivenByButtons(outcome);
        const error =
          isButtonsAlone && refused.errorMessage !== undefined
            ? { id: `${id}-${String(index)}`, text: refused.errorMessage }
            : undefined;
        return (
          <div
            key={identifier}
            className="staff-marks"
            role="group"
            {...(isNamed
              ? { "aria-labelledby": nameId }
              : { "aria-label": name })}
            aria-describedby={error?.id}
            data-invalid={error === undefined ? undefined : true}
            data-active={!isAlone && index === active ? true : undefined}
          >
            {isNamed ? (
              <span id={nameId} className="provatia-field-label">
                {name}
              </span>
            ) : null}
            {marks.length === 0 ? null : (
              <div
                className="staff-marks-given"
                data-columns={marksColumns(marks.length)}
                onClick={(event) => {
                  // A mark given with a pointer is recorded with Enter too.
                  if (event.detail > 0) {
                    event.currentTarget
                      .closest("form")
                      ?.querySelector<HTMLElement>("[type='submit']")
                      ?.focus();
                  }
                }}
              >
                {marks.map((mark) => (
                  <Button
                    key={mark}
                    isPressed={value === String(mark)}
                    onPress={() => give(outcome, String(mark))}
                  >
                    {new Intl.NumberFormat(language).format(mark)}
                  </Button>
                ))}
              </div>
            )}
            {isButtonsAlone ? (
              error === undefined ? null : (
                <p id={error.id} className="provatia-field-error" role="alert">
                  {error.text}
                </p>
              )
            ) : (
              <TextField
                label={marks.length === 0 ? name : words.anotherMark}
                description={shownRange(outcome, language, areaStrings)}
                name={identifier}
                inputMode={numberKeys(
                  outcome.base_type === "integer",
                  outcome.minimum,
                )}
                autoComplete="off"
                isRequired
                value={value}
                onChange={(typed) => give(outcome, typed)}
                {...refused}
              />
            )}
          </div>
        );
      })}
      <Details
        label={words.comment}
        refusal={recording.refusal}
        isFilled={comment !== ""}
      >
        <TextField
          label={words.comment}
          description={
            taken.comment_shown
              ? words.commentForCandidate
              : words.commentForStaff
          }
          name="comment"
          lines={COMMENT_LINES}
          value={comment}
          onChange={(written) => {
            setMark((before) => ({ ...before, comment: written }));
          }}
          {...errorAt(recording.refusal, rules, "/comment")}
        />
      </Details>
    </SavedForm>
  );
}
