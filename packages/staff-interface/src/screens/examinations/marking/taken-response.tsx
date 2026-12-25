/**
 * A response reserved to the marker, at a path of its own, so that a page
 * loaded again shows it again: the question with its rubric and the answer,
 * and beside it the mark. Once it is recorded, the next response of the
 * question opens by itself.
 */
import type { MarkingProgress, TakenResponse } from "@provatia/platform-client";
import { Fragment, type ReactNode } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button } from "../../../components/index.ts";
import { useDrafts } from "../../../forms/draft-store.tsx";
import { FileButton } from "../../../forms/file-button.tsx";
import { shownClock } from "../../../language/time.ts";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate } from "../../../navigation/routing.tsx";
import { filesOf, ItemShown } from "../../../shown/item-shown.tsx";
import { Recording } from "../../../shown/recording.tsx";
import { UnscannedFiles } from "../../../shown/unscanned-files.tsx";
import { useToast } from "../../../toast.tsx";
import { questionName } from "../question.ts";
import { markDraft, MarkForm } from "./mark-form.tsx";
import { awaitingOf, useTaking } from "./taking.ts";

/** The marks `marks` of a response to decide between, in the order given. */
function MarksToAdjudicate({
  marks,
}: {
  readonly marks: NonNullable<TakenResponse["marks"]>;
}): ReactNode {
  const words = examinationsStrings.useStrings().marking;
  const number = new Intl.NumberFormat(useLanguage());
  return (
    <section className="staff-section">
      <h2>{words.marks}</h2>
      <p>{words.adjudicationPurpose}</p>
      {marks.map(({ values, comment }, index) => (
        <dl key={index} className="staff-facts">
          {Object.entries(values).map(([outcome, value]) => (
            <Fragment key={outcome}>
              <dt>{words.markNumber(String(index + 1))}</dt>
              <dd>
                {Object.keys(values).length === 1 ? null : `${outcome}: `}
                {number.format(value)}
              </dd>
            </Fragment>
          ))}
          {comment === undefined ? null : (
            <>
              <dt>{words.comment}</dt>
              <dd className="staff-written">{comment}</dd>
            </>
          )}
        </dl>
      ))}
    </section>
  );
}

/** The screen of the response `response` to `item` of `examination`. */
export function TakenResponseScreen({
  examination,
  item,
  response,
}: {
  readonly examination: string;
  /** The item's key in the examination's test. */
  readonly item: string;
  readonly response: string;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.marking;
  const language = useLanguage();
  const say = useToast();
  const { value: taken, refusal } = useLoaded<TakenResponse>(
    `/v1/responses/${response}`,
  );
  const progress = useLoaded<MarkingProgress>(
    `/v1/examinations/${examination}/marking-progress`,
    { isAside: true },
  );
  const taking = useTaking(examination);
  const navigate = useNavigate();
  const returning = useOperation();
  const drafts = useDrafts();
  const list = `/examinations/${examination}/marking`;
  const parent = { to: list, title: taken?.examination_title ?? words.title };
  if (taken === undefined) {
    const { title } = words;
    return refusal?.status === 404 ? (
      <Page title={title} parent={parent}>
        <p>{words.notReserved}</p>
      </Page>
    ) : (
      <UnreadPage title={title} parent={parent} refusal={refusal} />
    );
  }

  const purpose = taken.marks === undefined ? "mark" : "adjudication";
  const counted = progress.value?.items.find((each) => each.item === item);
  const left = counted === undefined ? 0 : awaitingOf(counted)[purpose];
  const files = filesOf(taken.responses);
  const recorded = async (mark: string, isSettled: boolean) => {
    // Said before the next response is asked for, which may take a while.
    say(words.recorded(mark));
    const next = await taking.take(item, purpose);
    if (next?.ok !== true) {
      // What is left may be the second mark of a response this marker has
      // marked, or be with another marker. The list says why another answer
      // gave none, as one that was lost.
      if (
        next?.problem?.code === "no_response_to_mark" &&
        (!isSettled || left > 1)
      ) {
        say(`${words.recorded(mark)} ${strings.problems.no_response_to_mark}`);
      }
      navigate(list);
    }
  };
  const giveBack = async () => {
    const returned = await returning.send(
      "DELETE",
      `/v1/responses/${taken.id}/reservation`,
    );
    if (returned !== undefined) {
      drafts.discard(markDraft(taken.id));
      say(words.returned);
      navigate(list);
    }
  };
  return (
    <div className="staff-marking">
      <div className="staff-response">
        <Page
          title={questionName(taken, areaStrings)}
          parent={parent}
          lead={left === 0 ? undefined : <p>{words.left(left)}</p>}
        />
        <ItemShown answered={taken} />
        {files.length === 0 ? null : <UnscannedFiles />}
        {files.map((file, index) => (
          <Fragment key={file.id}>
            {file.mime.startsWith("audio/") ? (
              <Recording
                path={`/v1/responses/${taken.id}/files/${file.id}`}
                label={words.recording(String(index + 1))}
              />
            ) : null}
            <FileButton
              label={words.saveFile(String(index + 1), file.mime)}
              path={`/v1/responses/${taken.id}/files/${file.id}`}
              // The marker is not given the name the candidate gave it, and
              // the browser adds the extension of its media type.
              name={`${taken.id}-${String(index + 1)}`}
            />
          </Fragment>
        ))}
      </div>
      <div className="staff-rating">
        {taken.marks === undefined ? null : (
          <MarksToAdjudicate marks={taken.marks} />
        )}
        <MarkForm
          taken={taken}
          onRecorded={(mark, isSettled) => {
            // The taking shows a refusal, and never rejects.
            void recorded(mark, isSettled);
          }}
        />
        <div className="staff-aside">
          {taken.reservation_ends_at === null ? null : (
            <p>
              {words.reservedUntil(
                shownClock(taken.reservation_ends_at, language),
              )}
            </p>
          )}
          <RefusalNotice refusal={returning.refusal} />
          <Button
            variant="text"
            onPress={() => {
              // The operation shows a refusal, and never rejects.
              void giveBack();
            }}
          >
            {words.return}
          </Button>
          <p>{words.returnPurpose}</p>
        </div>
      </div>
    </div>
  );
}
