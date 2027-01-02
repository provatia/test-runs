/**
 * Withdrawing the candidate of a result after the close, the way back, the way
 * back from an ending for misconduct, and holding a result back: what follows
 * for the result, its score report, and the ranks, and the reason
 * (`specs/platform/staff-interface/results` "Result withdrawn after the close",
 * "Termination lifted on a result", and "Results held back are said").
 */
import type {
  ExaminationInFull,
  ResultOfOneAttempt,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { ActorName, useActorNames } from "../../../api/actor-names.tsx";
import { request } from "../../../api/api.ts";
import { useLoaded } from "../../../api/loading.ts";
import { isStill, useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import { Button, Notice, TextField } from "../../../components/index.ts";
import { Form } from "../../../forms/form.tsx";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate } from "../../../navigation/routing.tsx";
import { shownMoment } from "../../../time/shown.ts";
import { useToast } from "../../../toast.tsx";

/** The lines the reason starts with. */
const REASON_LINES = 3;

/**
 * The withdrawal the entry of `result` stands under, if a request made it:
 * a move, which has no way back, is none.
 */
export function standingWithdrawal({
  withdrawn,
  withdrawals,
}: ResultOfOneAttempt): ResultOfOneAttempt["withdrawals"][number] | undefined {
  const last = withdrawals.at(-1);
  return withdrawn && last?.type === "entry.withdrawn" ? last : undefined;
}

/** That the candidate of `result` is withdrawn, since when, by whom, and why. */
export function WithdrawnNotice({
  result,
  names,
}: {
  readonly result: ResultOfOneAttempt;
  /** The names of those who act, by identifier, as far as they are known. */
  readonly names: ReadonlyMap<string, string>;
}): ReactNode {
  const words = examinationsStrings.useStrings().withdrawals;
  const language = useLanguage();
  const made = standingWithdrawal(result);
  if (!result.withdrawn) {
    return null;
  }
  return (
    <Notice>
      {made === undefined ? (
        <p>{words.byMove}</p>
      ) : (
        <>
          <p>
            {words.since(shownMoment(made.occurred_at, language))}{" "}
            <ActorName actor={made.actor} names={names} />
          </p>
          {made.reason === undefined ? null : (
            <p className="staff-written">{made.reason}</p>
          )}
        </>
      )}
    </Notice>
  );
}

/**
 * Gives `verdict` on the result of `attempt`, of `examination`: without one,
 * withdraws its candidate, or takes the withdrawal back where they are
 * withdrawn.
 */
export function WithdrawalScreen({
  examination,
  attempt,
  verdict,
}: {
  readonly examination: string;
  readonly attempt: string;
  readonly verdict?: "hold" | "termination-lifting";
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const say = useToast();
  const navigate = useNavigate();
  const changing = useOperation();
  const [reason, setReason] = useState("");
  const {
    value: result,
    refusal,
    renew,
  } = useLoaded<ResultOfOneAttempt>(`/v1/attempts/${attempt}/result`);
  const {
    value: held,
    refusal: unread,
    renew: renewHeld,
  } = useLoaded<ExaminationInFull>(`/v1/examinations/${examination}`);
  const names = useActorNames();
  /** What was pressed: refused, it does not become its opposite. */
  const [asked, setAsked] = useState<"reinstatement" | "withdrawal">();
  const { rules, reason: label, reasonDescriptions } = areaStrings.withdrawals;
  const parent = {
    to: `/examinations/${examination}/results/${attempt}`,
    title: result?.name ?? areaStrings.results.title,
  };
  if (result === undefined || held === undefined) {
    return (
      <UnreadPage
        title={areaStrings.withdrawals[verdict ?? "withdrawal"].title}
        parent={parent}
        refusal={refusal ?? unread}
      />
    );
  }
  const { name, entry, withdrawn } = result;
  const back = withdrawn ? "reinstatement" : "withdrawal";
  const action = verdict ?? asked ?? back;
  const words = areaStrings.withdrawals[action];
  // Under the verdict that stays, they have neither a rank nor a report.
  const clears = verdict === "termination-lifting";
  const counts = !(clears ? withdrawn : result.terminated);
  const isSo: Readonly<Record<string, boolean>> = {
    reading: held.candidates_read !== "nothing",
    report: counts && held.score_reports,
    rank: counts && held.rank !== undefined,
    cohortScores: held.cohort_scores !== undefined,
  };
  return (
    <Page title={words.title} heading={words.heading(name)} parent={parent}>
      <WithdrawnNotice result={result} names={names} />
      <ul className="staff-notes">
        {words.follows
          .map((follows) =>
            typeof follows === "string"
              ? follows
              : isSo[follows.where] && follows.says,
          )
          .filter((sentence) => typeof sentence === "string")
          .map((sentence) => (
            <li key={sentence}>{sentence}</li>
          ))}
      </ul>
      <Form
        operation={changing}
        rules={rules}
        onSubmit={() => {
          setAsked(asked ?? back);
          return changing
            .send(
              "POST",
              verdict === "hold"
                ? `/v1/examinations/${examination}/hold`
                : `/v1/examinations/${examination}/entries/${entry}/${action}`,
              {
                body:
                  verdict === "hold"
                    ? { entries: [entry], reason }
                    : { reason },
                changes: {
                  tag: undefined,
                  renew: async () => {
                    await Promise.all([renew(), renewHeld()]);
                  },
                },
                // Withdrawn for another cause, which they have not read, they
                // are not taken back for the one that they have.
                ...(action === "withdrawal"
                  ? {}
                  : {
                      isAsTold: () =>
                        isStill(
                          request<ResultOfOneAttempt>(
                            "GET",
                            `/v1/attempts/${attempt}/result`,
                          ),
                          (now) => {
                            const made = standingWithdrawal(now);
                            const read = standingWithdrawal(result);
                            return (
                              made === undefined ||
                              (made.actor === read?.actor &&
                                made.reason === read.reason)
                            );
                          },
                        ),
                    }),
              },
            )
            .then((changed) => {
              if (changed !== undefined) {
                say(words.done(name));
                navigate(parent.to);
              }
            });
        }}
      >
        <TextField
          label={label}
          description={
            reasonDescriptions[
              verdict === "hold"
                ? "withHeld"
                : clears
                  ? "withReport"
                  : "withResult"
            ]
          }
          name="reason"
          lines={REASON_LINES}
          isRequired
          value={reason}
          onChange={setReason}
          {...errorAt(changing.refusal, rules, "/reason")}
        />
        <Button type="submit" variant="primary">
          {words.heading(name)}
        </Button>
      </Form>
    </Page>
  );
}
