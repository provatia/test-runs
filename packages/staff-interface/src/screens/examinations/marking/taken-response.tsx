/**
 * A response reserved to the marker, or marked by them and open to a change,
 * at a path of its own, so that a page loaded again shows it again: the
 * question with its rubric and the answer, and beside it the mark. Once it is
 * recorded, the next response of the question opens by itself, and once it is
 * changed, the one they held before.
 */
import type { MarkingProgress, TakenResponse } from "@provatia/platform-client";
import { Fragment, type ReactNode } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { Button } from "../../../components/index.ts";
import { useDrafts } from "../../../forms/draft-store.tsx";
import { FileButton } from "../../../forms/file-button.tsx";
import { filesOf, ItemShown } from "../../../item/item-shown.tsx";
import { Recording } from "../../../item/recording.tsx";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate } from "../../../navigation/routing.tsx";
import { shownClock, shownEnd } from "../../../time/shown.ts";
import { useToast } from "../../../toast.tsx";
import { questionName } from "../question.ts";
import { pointsOf } from "../results/marks.tsx";
import { UnscannedFiles } from "../unscanned-files.tsx";
import { LastMark, useHeld, useWrittenMark } from "./last-mark.tsx";
import { markDraft, MarkForm } from "./mark-form.tsx";
import { awaitingOf, useTaking } from "./taking.ts";

/**
 * The terms of `mark`: what it gives each of `outcomes`, by `label`, and its
 * comment.
 */
function MarkGiven({
  label,
  outcomes,
  mark: { values, ranges, comment },
}: {
  readonly label: string;
  readonly outcomes: TakenResponse["outcomes"];
  readonly mark: NonNullable<TakenResponse["marks"]>[number];
}): ReactNode {
  const { marking: words, results } = examinationsStrings.useStrings();
  const language = useLanguage();
  const given = outcomes.filter(({ identifier }) =>
    Object.hasOwn(values, identifier),
  );
  return (
    <>
      {given.map(({ identifier, label: name = identifier }) => (
        <Fragment key={identifier}>
          <dt>{label}</dt>
          <dd>
            {given.length === 1 ? null : `${name}: `}
            {pointsOf(
              values[identifier] ?? 0,
              ranges[identifier],
              language,
              results,
            )}
          </dd>
        </Fragment>
      ))}
      {comment === undefined ? null : (
        <>
          <dt>{words.comment}</dt>
          <dd className="staff-written">{comment}</dd>
        </>
      )}
    </>
  );
}

/**
 * The marks that `taken` was given: the two to decide between, in the order
 * given, and the marker's own out of other points than the question is worth
 * since a rescoring, until they give another.
 */
function EarlierMarks({ taken }: { readonly taken: TakenResponse }): ReactNode {
  const words = examinationsStrings.useStrings().marking;
  const { marks, own_mark: own, earlier_mark: earlier } = taken;
  return (
    <>
      {marks === undefined ? null : (
        <section className="staff-section">
          <h2>{words.marks}</h2>
          <p>{words.adjudicationPurpose}</p>
          <dl className="staff-facts">
            {marks.map((mark, index) => (
              <MarkGiven
                key={index}
                label={words.markNumber(String(index + 1))}
                outcomes={taken.outcomes}
                mark={mark}
              />
            ))}
          </dl>
        </section>
      )}
      {earlier === undefined || own !== undefined ? null : (
        <section className="staff-section">
          <h2>{words.earlierMark}</h2>
          <p>{words.earlierMarkReason}</p>
          <dl className="staff-facts">
            <MarkGiven
              label={words.yourMark}
              outcomes={taken.outcomes}
              mark={earlier}
            />
          </dl>
        </section>
      )}
    </>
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
  const written = useWrittenMark();
  const {
    value: taken,
    tag,
    renew,
    refusal,
  } = useLoaded<TakenResponse>(`/v1/responses/${response}`);
  const progress = useLoaded<MarkingProgress>(
    `/v1/examinations/${examination}/marking-progress`,
    { isAside: true },
  );
  const taking = useTaking(examination);
  const navigate = useNavigate();
  const returning = useOperation();
  const drafts = useDrafts();
  const held = useHeld();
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

  const { last_mark: last, own_mark: own } = taken;
  const outcomes = taken.outcomes.map(({ identifier }) => identifier);
  const purpose = taken.marks === undefined ? "mark" : "adjudication";
  const counted = progress.value?.items.find((each) => each.item === item);
  const left = counted === undefined ? 0 : awaitingOf(counted)[purpose];
  const files = filesOf(taken.responses);
  const goBack = () => {
    navigate(held === undefined ? list : `${list}/${held}`);
  };
  const goOn = async (mark: string) => {
    // Said before the next response is asked for, which may take a while.
    say(words.recorded(mark));
    if (own !== undefined) {
      goBack();
      return;
    }
    const next = await taking.take(item, purpose);
    if (next?.ok !== true) {
      // What is left is with another marker. The list says why another
      // answer gave none, as one that was lost.
      if (next?.problem?.code === "no_response_to_mark" && left > 1) {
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
          lead={
            <>
              {own === undefined ? null : (
                <p>
                  {words.ownMark(
                    written(own.values, outcomes),
                    shownEnd(own.marked_at, language),
                  )}
                </p>
              )}
              <p>
                {own !== undefined || left === 0
                  ? null
                  : `${words.left(left)} `}
                {last === undefined ? null : (
                  <LastMark
                    examination={examination}
                    last={last}
                    says={own === undefined ? words.lastMark : words.markBefore}
                    shown={{ item, outcomes }}
                    held={
                      own === undefined
                        ? `${encodeURIComponent(item)}/${response}`
                        : held
                    }
                  />
                )}
              </p>
              {taken.stands_at_once ? <p>{words.standsAtOnce}</p> : null}
            </>
          }
        />
        <ItemShown answered={taken} files={`/v1/responses/${taken.id}/files`} />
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
              label={words.saveFile(
                String(index + 1),
                file.extension === undefined ? file.mime : `.${file.extension}`,
              )}
              path={`/v1/responses/${taken.id}/files/${file.id}`}
              // Without an extension, the browser adds that of the media type,
              // if it knows one.
              name={[
                `${taken.id}-${String(index + 1)}`,
                ...(file.extension === undefined ? [] : [file.extension]),
              ].join(".")}
            />
          </Fragment>
        ))}
      </div>
      <div className="staff-rating">
        <EarlierMarks taken={taken} />
        <MarkForm
          taken={taken}
          read={{ tag, renew }}
          onRecorded={(mark) => {
            // The taking shows a refusal, and never rejects.
            void goOn(mark);
          }}
          onKept={goBack}
        />
        {own === undefined ? (
          <div className="staff-aside">
            {taken.reservation_ends_at === null ? null : (
              <p>
                {words.reservedUntil(
                  shownClock(taken.reservation_ends_at, language),
                )}
              </p>
            )}
            <RefusalNotice refusal={returning.refusal} />
            <Button variant="text" onPress={giveBack}>
              {words.return}
            </Button>
            <p>{words.returnPurpose}</p>
          </div>
        ) : null}
      </div>
    </div>
  );
}
