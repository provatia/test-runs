/**
 * The questions of an examination whose keys staff check, before they release
 * its results or, where candidates read theirs as they end, while they come:
 * how many chose the right option of each, how many the wrong one chosen most,
 * and whether the key is in doubt, until staff say that it is right or rescore
 * with a correction; how many questions were not checked, and why; and whether
 * the whole key may be another paper's.
 */
import type {
  ExaminationInFull,
  ReleaseCounts,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Highlight, Notice, Row, Rows } from "../../../components/index.ts";
import { ConfirmedButton } from "../../../forms/confirmed-button.tsx";
import { focusHeading } from "../../../heading.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { useToast } from "../../../toast.tsx";
import { questionName } from "../question.ts";

type RightAnswers = ReleaseCounts["keys_to_check"][number];
type CountedOption = NonNullable<NonNullable<RightAnswers["question"]>["key"]>;

/** How many of `toCheck` have their keys in doubt. */
export function countDoubted(toCheck: readonly RightAnswers[]): number {
  return toCheck.filter(({ key_doubted: isDoubted }) => isDoubted).length;
}

/** What an option is called in a sentence: its letter, or else its words. */
function optionName({ label, text }: CountedOption): string {
  return label !== undefined && /^\p{L}$/u.test(label)
    ? label
    : `“${label ?? text ?? ""}”`;
}

/**
 * The questions `toCheck`, those `unchecked`, and of the keys `inDoubt` those
 * of questions that `toCheck` does not name, or nothing without any.
 */
export function KeysToCheck({
  examination: {
    id,
    state,
    results_released: releasedBy,
    candidates_may_cancel: mayCancel,
  },
  counts: {
    keys_to_check: toCheck,
    keys_unchecked: unchecked,
    wrong_options_lead: isOfAnother,
    releasable,
    not_final: notFinal,
    released,
  },
  inDoubt,
  readsContent,
  confirms,
  onConfirmed,
}: {
  readonly examination: Pick<
    ExaminationInFull,
    "id" | "state" | "results_released" | "candidates_may_cancel"
  >;
  readonly counts: Pick<
    ReleaseCounts,
    | "keys_to_check"
    | "keys_unchecked"
    | "wrong_options_lead"
    | "releasable"
    | "not_final"
    | "released"
  >;
  /** How many keys are in doubt. */
  readonly inDoubt: number;
  /** Whether the staff member may open a question. */
  readonly readsContent: boolean;
  /** Whether the staff member may say that a key is right. */
  readonly confirms: boolean;
  readonly onConfirmed: () => void;
}): ReactNode {
  const confirming = useOperation({ isOfRows: true });
  const say = useToast();
  const strings = examinationsStrings.useStrings();
  const { keysToCheck: words, questions } = strings.results;
  const language = useLanguage();
  const percent = new Intl.NumberFormat(language, { style: "percent" });
  const confirm = async ({
    item,
    version,
    title,
  }: NonNullable<RightAnswers["question"]>) => {
    const confirmed = await confirming.send(
      "POST",
      `/v1/examinations/${id}/key-confirmation`,
      { body: { item, version } },
    );
    if (confirmed !== undefined) {
      say(words.confirmed(title));
      onConfirmed();
      // The button pressed goes with its question.
      focusHeading();
    }
  };
  const isReadAtOnce =
    releasedBy === "at_completion" || (mayCancel && state === "published");
  const areReleased = released > 0 && releasable + notFinal === 0;
  const untold = inDoubt - countDoubted(toCheck);
  const ofAnother = isOfAnother ? <Notice>{words.ofAnother}</Notice> : null;
  const leftOut = (
    <>
      {untold > 0 ? (
        <p>{`${strings.examinations.keysInDoubt(untold)}. ${words.untold}`}</p>
      ) : null}
      {unchecked.length === 0 ? null : (
        <p className="provatia-field-description">
          {words.unchecked(
            new Intl.ListFormat(language).format(
              unchecked.map(({ reason, questions: count }) =>
                words.reasons[reason](count),
              ),
            ),
          )}
        </p>
      )}
    </>
  );
  return toCheck.length === 0 ? (
    <>
      {ofAnother}
      {leftOut}
    </>
  ) : (
    <section className="staff-section">
      <h2>{words.title}</h2>
      {ofAnother}
      <p>
        {toCheck.some(({ question }) => question === undefined)
          ? words.askToCheck
          : [
              isReadAtOnce
                ? words.checkAtOnce
                : areReleased
                  ? words.checkReleased
                  : words.check,
              confirms ? words.ifWrong : words.askIfWrong,
              ...(isReadAtOnce ? [] : [words.everyQuestion]),
            ].join(" ")}
      </p>
      <RefusalNotice
        refusal={confirming.refusal}
        rules={{ invalid_request: words.notInDoubt }}
      />
      <Rows
        label={words.title}
        rows={toCheck}
        rowKey={({ number, question }) => question?.item ?? String(number)}
      >
        {({
          number,
          opened,
          right,
          key_doubted: isDoubted,
          corrected: isCorrected,
          question,
        }) => {
          const named = [
            ...(number === undefined
              ? []
              : [questionName({ number }, strings)]),
            ...(question === undefined ? [] : [question.title]),
          ].join(": ");
          const { key, most_chosen_wrong: wrong } = question ?? {};
          const chosen =
            key === undefined
              ? []
              : [
                  words.choseKey(key.chosen, optionName(key)),
                  ...(wrong === undefined
                    ? []
                    : [words.chose(wrong.chosen, optionName(wrong))]),
                ];
          return (
            <Row
              title={
                question === undefined || !readsContent ? (
                  named
                ) : (
                  <Link to={`/item-bank/${question.item}`}>{named}</Link>
                )
              }
              value={words.share(percent.format(right / opened))}
              actions={
                !isDoubted ||
                !confirms ||
                question === undefined ? undefined : isCorrected ? (
                  <ActionLink
                    to={`/examinations/${id}/results/rescoring`}
                    label={strings.examinations.ofExamination(
                      strings.results.rescore,
                      question.title,
                    )}
                  >
                    {strings.results.rescore}
                  </ActionLink>
                ) : (
                  <ConfirmedButton
                    label={words.isRight}
                    name={strings.examinations.ofExamination(
                      words.isRight,
                      question.title,
                    )}
                    confirmation={{
                      title: words.confirmTitle(named),
                      consequences: words.confirmConsequences,
                    }}
                    onConfirm={() => confirm(question)}
                  />
                )
              }
            >
              {isDoubted ? (
                <>
                  <Highlight>{questions.doubts.key}</Highlight>{" "}
                  {[...chosen, ...(isCorrected ? [words.corrected] : [])].join(
                    " ",
                  )}
                </>
              ) : (
                chosen.join(" ") || undefined
              )}
            </Row>
          );
        }}
      </Rows>
      {leftOut}
    </section>
  );
}
