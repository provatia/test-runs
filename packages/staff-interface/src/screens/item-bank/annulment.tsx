/**
 * Giving everyone in an examination the points of a question found faulty,
 * whatever they answered: how many people it reaches, asked with the reason
 * before it is done (`specs/platform/staff-interface/questions` "Points of a
 * faulty question for everyone").
 */
import type {
  AnnulmentOfQuestion,
  Answer,
  ExaminationOfContent,
  RescoredExamination,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";
import { flushSync } from "react-dom";

import { request } from "../../api/api.ts";
import { readEvery } from "../../api/lists.ts";
import { isStill, type Operation, useOperation } from "../../api/operation.ts";
import { detailsAt, errorAt } from "../../api/refusal.tsx";
import { Button, Modal, TextField } from "../../components/index.ts";
import { Form } from "../../forms/form.tsx";
import { focusHeading } from "../../heading.ts";
import { useStrings } from "../../locales/localization.tsx";
import { itemBankStrings } from "../../locales/part-strings.ts";
import { ActionLink } from "../../navigation/routing.tsx";
import { useToast } from "../../toast.tsx";
import { LackingResult } from "../lacking-result.tsx";

/** The lines the reason starts with. */
const REASON_LINES = 2;

/** Whom giving everyone in the examination `id` the points of `question` reaches. */
function reachPath(id: string, question: string): string {
  return `/v1/examinations/${id}/annulments/${question}`;
}

/** What was read, unless it was refused. */
function valueOf<Value>(read: Answer<Value>): Value | undefined {
  return read.ok ? read.value : undefined;
}

/** The examination, and what the dialog of its annulment is closed with. */
interface Asked {
  readonly examination: ExaminationOfContent;
  readonly onClose: () => void;
}

/** Asks whether everyone `reached` gets the points of `question`, and why. */
function Asking({
  question,
  examination: { id, title, released, versions },
  reached: {
    candidates,
    still_writing: writing,
    maximum,
    leaves_engine_score: leavesEngineScore,
    compares_candidates: comparesCandidates,
  },
  isLatest,
  onClose,
  onAnnulled,
  onReached,
  renew,
}: Asked & {
  readonly question: string;
  readonly reached: AnnulmentOfQuestion;
  readonly isLatest: boolean;
  readonly onAnnulled: () => void;
  /** Asks anew with whom it reaches `now`, and with how many points. */
  readonly onReached: (now: AnnulmentOfQuestion) => void;
  /** Reads the examinations of the question again. */
  readonly renew: () => Promise<void>;
}): ReactNode {
  const { cancel } = useStrings();
  const words = itemBankStrings.useStrings().used.annulment;
  const say = useToast();
  const annulling = useOperation();
  const [reason, setReason] = useState("");
  /** The versions of the question that score it. */
  const scoredBy = versions.join(", ");
  const [scoredAtFirst] = useState(scoredBy);
  const path = reachPath(id, question);
  /**
   * Whether a colleague has changed nothing of it, as `reading` gives it: a
   * right key may be in force since, which gives other points. How many people
   * there are and how many write changes by itself, and would hold this back
   * for as long as it does.
   */
  const isAsTold = async (reading: Promise<Answer<AnnulmentOfQuestion>>) => {
    const isReached = await isStill(
      reading,
      (now) =>
        now.refusal === undefined &&
        now.maximum === maximum &&
        now.leaves_engine_score === leavesEngineScore &&
        now.compares_candidates === comparesCandidates,
    );
    return isReached.ok && isReached.value
      ? isStill(
          readEvery<ExaminationOfContent>(
            `/v1/content/${question}/examinations`,
          ),
          (every) =>
            every.every(
              (listed) =>
                listed.id !== id ||
                (listed.versions.join(", ") === scoredBy &&
                  listed.released > 0 === released > 0),
            ),
        )
      : isReached;
  };
  const consequences = [
    ...(scoredBy === scoredAtFirst ? [] : [words.scoredNow(scoredBy)]),
    words.reaches,
    ...(comparesCandidates ? [words.comparesCandidates] : []),
    ...(released > 0 ? [words.released] : []),
    ...(writing > 0 ? [words.stillWriting(writing)] : []),
    ...(isLatest ? [words.keepsQuestion] : []),
    ...(leavesEngineScore ? [words.leavesEngineScore] : []),
  ];
  const annul = async () => {
    /** What was read as it was confirmed, where it is not as it was told. */
    let changed: AnnulmentOfQuestion | undefined;
    const answer = await annulling.answerTo<RescoredExamination>(
      "POST",
      `/v1/examinations/${id}/rescoring`,
      {
        body: { item: question, annulled: true, reason },
        changes: {
          tag: undefined,
          renew: async () => {
            const now =
              changed ??
              valueOf(await request<AnnulmentOfQuestion>("GET", path));
            if (now !== undefined) {
              onReached(now);
            }
            await renew();
          },
        },
        isAsTold: async () => {
          const reading = request<AnnulmentOfQuestion>("GET", path);
          const told = await isAsTold(reading);
          changed = told.ok && !told.value ? valueOf(await reading) : undefined;
          return told;
        },
      },
    );
    if (answer?.ok === true) {
      say(words.done(title));
      onAnnulled();
    } else if (detailsAt(answer, "/item").length > 0) {
      annulling.refuse();
      // Where it cannot be read, the dialog says why, and keeps the reason.
      const now = await annulling.send<AnnulmentOfQuestion>("GET", path);
      if (now !== undefined) {
        onReached(now.value);
      }
    }
  };
  return (
    <Modal
      title={words.title(title, maximum)}
      question={<p>{consequences.join(" ")}</p>}
      onCancel={onClose}
    >
      <Form operation={annulling} rules={words.rules} onSubmit={annul}>
        <TextField
          label={words.reason}
          description={words.reasonDescription}
          name="reason"
          lines={REASON_LINES}
          isRequired
          value={reason}
          onChange={setReason}
          {...errorAt(annulling.refusal, words.rules, "/reason")}
        />
        <LackingResult examination={id} refusal={annulling.refusal} />
        <div className="provatia-dialog-actions">
          <Button type="submit" variant="primary">
            {words.give(candidates, maximum)}
          </Button>
          <Button onPress={onClose}>{cancel}</Button>
        </div>
      </Form>
    </Modal>
  );
}

/** Says why nobody gets the points so, and what to do in its place. */
function Refused({
  examination: { id },
  refusal,
  onClose,
}: Asked & {
  readonly refusal: "marked" | "no_highest_score";
}): ReactNode {
  const words = itemBankStrings.useStrings().used.annulment;
  const { title, remedy } = words.refusals[refusal];
  return (
    <Modal title={title} question={<p>{remedy}</p>} onCancel={onClose}>
      <div className="provatia-dialog-actions">
        {refusal === "marked" ? (
          <ActionLink to={`/examinations/${id}/results`}>
            {words.toResults}
          </ActionLink>
        ) : null}
        <Button onPress={onClose}>{words.close}</Button>
      </div>
    </Modal>
  );
}

/**
 * The button that gives everyone in `examination` the points of `question`,
 * once whom it reaches is read by `reading`, an operation of the rows it stands
 * in, and confirmed.
 */
export function AnnulmentButton({
  question,
  examination,
  isLatest,
  reading,
  renew,
}: {
  /** The identifier of the question. */
  readonly question: string;
  readonly examination: ExaminationOfContent;
  /** Whether its latest version scores the examination. */
  readonly isLatest: boolean;
  readonly reading: Operation;
  /** Reads the examinations of the question again. */
  readonly renew: () => Promise<void>;
}): ReactNode {
  const { used: words } = itemBankStrings.useStrings();
  const say = useToast();
  const [reached, setReached] = useState<AnnulmentOfQuestion>();
  const { id, title } = examination;
  const onClose = () => setReached(undefined);
  const finish = () => {
    flushSync(onClose);
    // The button that opened the dialog goes from the row.
    focusHeading({ preventScroll: true });
    void renew();
  };
  const askOf = (now: AnnulmentOfQuestion) => {
    if (now.refusal === "annulled") {
      say(words.annulment.doneBefore(title));
      finish();
    } else {
      setReached(now);
    }
  };
  const ask = async () => {
    const read = await reading.send<AnnulmentOfQuestion>(
      "GET",
      reachPath(id, question),
    );
    if (read !== undefined) {
      askOf(read.value);
    }
  };
  return (
    <>
      <Button variant="text" label={words.annulOf(title)} onPress={ask}>
        {words.annul}
      </Button>
      {reached === undefined ||
      reached.refusal === "annulled" ? null : reached.refusal === undefined ? (
        <Asking
          question={question}
          examination={examination}
          reached={reached}
          isLatest={isLatest}
          onClose={onClose}
          onAnnulled={finish}
          onReached={askOf}
          renew={renew}
        />
      ) : (
        <Refused
          examination={examination}
          refusal={reached.refusal}
          onClose={onClose}
        />
      )}
    </>
  );
}
