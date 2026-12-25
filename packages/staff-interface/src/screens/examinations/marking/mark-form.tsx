/**
 * The mark of a response: a button for each mark it may be given, the same
 * by a key, and one more press that records it, since a mark recorded is
 * not taken back. A comment waits until it is asked for.
 */
import type {
  OutcomeToMark,
  RecordedMark,
  TakenResponse,
} from "@provatia/platform-client";
import { type ReactNode, useId, useState } from "react";

import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import { Button, TextField } from "../../../components/index.ts";
import { useSentDraft } from "../../../forms/drafts.tsx";
import { Details } from "../../../forms/form.tsx";
import { useKeys, useKeysSetting } from "../../../keys.ts";
import { enteredPoints } from "../../../language/entered-number.ts";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/examinations/strings.ts";
import type { Language } from "../../../locales/locale.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { SavedForm } from "../saved-form.tsx";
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

/**
 * The keyboard a touch screen offers for a value of `outcome`: one of
 * digits alone lacks a minus sign on some, so a value that may be below
 * zero is given the whole one.
 */
function inputMode({
  base_type: type,
  minimum,
}: OutcomeToMark): "text" | "numeric" | "decimal" {
  return minimum === undefined || minimum < 0
    ? "text"
    : type === "integer"
      ? "numeric"
      : "decimal";
}

/** Whether whole marks alone are given to `outcome`, each by its button. */
function isGivenByButtons(outcome: OutcomeToMark): boolean {
  return outcome.base_type === "integer" && wholeMarks(outcome).length > 0;
}

/** A mark as it is entered. */
interface EnteredMark {
  /** The value of each outcome, by its identifier. */
  readonly values: Readonly<Record<string, string>>;
  readonly comment: string;
}

/** A mark of which nothing is entered. */
const NO_MARK: EnteredMark = { values: {}, comment: "" };

/** The key under which the mark of `response` is kept while it is entered. */
export function markDraft(response: string): string {
  return `mark ${response}`;
}

/** The form that records a mark of `taken`, which `onRecorded` is told. */
export function MarkForm({
  taken,
  onRecorded,
}: {
  readonly taken: TakenResponse;
  readonly onRecorded: (mark: string, isSettled: boolean) => void;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.marking;
  const language = useLanguage();
  const recording = useOperation();
  const [, setKeysOn] = useKeysSetting();
  const {
    draft: { values, comment },
    setDraft: setMark,
    isSaving,
    save,
  } = useSentDraft(markDraft(taken.id), NO_MARK);
  const id = useId();
  const [isRecorded, setIsRecorded] = useState(false);
  const [active, setActive] = useState(0);
  const { outcomes } = taken;
  const isAlone = outcomes.length === 1;
  const rules = {
    "/comment": words.commentRule,
    ...Object.fromEntries(
      outcomes.map((outcome) => [
        `/values/${outcome.identifier}`,
        isGivenByButtons(outcome) ? words.valueRule : words.typedValueRule,
      ]),
    ),
  };
  const valueOf = ({ identifier }: OutcomeToMark) => values[identifier] ?? "";
  const give = (outcome: OutcomeToMark, value: string) => {
    setActive(outcomes.indexOf(outcome));
    setMark((before) => ({
      ...before,
      values: { ...before.values, [outcome.identifier]: value },
    }));
  };
  const given = outcomes.map(valueOf).join(" + ");

  const record = async () => {
    const recorded = await recording.send<RecordedMark>(
      "POST",
      `/v1/responses/${taken.id}/marks`,
      {
        body: {
          values: Object.fromEntries(
            outcomes.map((outcome) => [
              outcome.identifier,
              enteredPoints(valueOf(outcome)),
            ]),
          ),
          ...(comment.trim() === "" ? {} : { comment }),
        },
      },
    );
    if (recorded !== undefined) {
      setIsRecorded(true);
      onRecorded(given, recorded.value.settled);
    }
    return recorded !== undefined;
  };
  // Once it is recorded, the next response is on its way.
  const isClosed = isSaving || isRecorded;
  const submit = () => {
    if (!isClosed) {
      // The operation shows a refusal, and never rejects.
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
    const typed = afterKey(outcome, valueOf(outcome), key);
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
          <Button
            variant="primary"
            type="submit"
            {...(areKeysOn ? { shortcut: "Enter" } : {})}
          >
            {outcomes.some((outcome) => valueOf(outcome) === "")
              ? words.record
              : words.recordMark(given)}
          </Button>
          <p className="staff-keys">
            {areKeysOn ? words.keysOn : null}{" "}
            <Button
              variant="text"
              onPress={() => {
                setKeysOn(!areKeysOn);
              }}
            >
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
        const name = isAlone ? words.yourMark : identifier;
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
            aria-label={name}
            aria-describedby={error?.id}
            data-invalid={error === undefined ? undefined : true}
            data-active={!isAlone && index === active ? true : undefined}
          >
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
                    onPress={() => {
                      give(outcome, String(mark));
                    }}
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
                inputMode={inputMode(outcome)}
                autoComplete="off"
                isRequired
                value={value}
                onChange={(typed) => {
                  give(outcome, typed);
                }}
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
