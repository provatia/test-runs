/**
 * Withdrawing the candidate of a result after the close, and the way back:
 * what follows for the result, its score report, and the ranks, and the
 * reason, which stays with the result (`specs/platform/staff-interface`
 * "Result withdrawn after the close").
 */
import type { Entry, ResultOfOneAttempt } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { ActorName } from "../../../api/actor-names.tsx";
import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import { Button, Notice, TextField } from "../../../components/index.ts";
import { Form } from "../../../forms/form.tsx";
import { shownMoment } from "../../../language/time.ts";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate } from "../../../navigation/routing.tsx";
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
            {words.since(shownMoment(made.occurred_at, language, false))}{" "}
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
 * Withdraws the candidate of the result of `attempt`, of `examination`, or
 * takes the withdrawal back where they are withdrawn.
 */
export function WithdrawalScreen({
  examination,
  attempt,
}: {
  readonly examination: string;
  readonly attempt: string;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const say = useToast();
  const navigate = useNavigate();
  const changing = useOperation();
  const [reason, setReason] = useState("");
  const { value: result, refusal } = useLoaded<ResultOfOneAttempt>(
    `/v1/attempts/${attempt}/result`,
  );
  const { rules, reason: label, reasonDescription } = areaStrings.withdrawals;
  const parent = {
    to: `/examinations/${examination}/results/${attempt}`,
    title: result?.name ?? areaStrings.results.title,
  };
  if (result === undefined) {
    return (
      <UnreadPage
        title={areaStrings.withdrawals.withdrawal.title}
        parent={parent}
        refusal={refusal}
      />
    );
  }
  const { name, entry, withdrawn } = result;
  const action = withdrawn ? "reinstatement" : "withdrawal";
  const words = areaStrings.withdrawals[action];
  return (
    <Page title={words.title} heading={words.heading(name)} parent={parent}>
      <ul className="staff-notes">
        {words.follows.map((sentence) => (
          <li key={sentence}>{sentence}</li>
        ))}
      </ul>
      <Form
        operation={changing}
        rules={rules}
        onSubmit={() => {
          // The operation shows a refusal, and never rejects.
          void changing
            .send<Entry>(
              "POST",
              `/v1/examinations/${examination}/entries/${entry}/${action}`,
              { body: { reason } },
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
          description={reasonDescription}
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
