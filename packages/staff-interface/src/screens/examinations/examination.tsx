/**
 * The screen of an examination: where it stands, the one thing it needs
 * next, the way to everything else of it, and, seldom used, its close, its
 * deletion, and who changed it.
 */
import type { ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import {
  focusHeading,
  Highlight,
  Popover,
  Row,
  Rows,
} from "../../components/index.ts";
import { ConfirmedButton } from "../../forms/confirmed-button.tsx";
import { shownDate, shownWindow } from "../../language/time.ts";
import { examinationsStrings } from "../../locales/examinations/strings.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { ChangesLink, seesChanges } from "../../navigation/changes-link.tsx";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { ActionLink, Link, useNavigate } from "../../navigation/routing.tsx";
import { useToast } from "../../toast.tsx";
import { Publication } from "./publication.tsx";
import { changesWhole, type Reach } from "./reach.ts";
import { RoomStaff } from "./room-staff.tsx";
import { SharedNotice } from "./shared-items.tsx";
import {
  FOLLOWED_AFTER_MILLISECONDS,
  needsNobody,
  shownOpening,
  stageOf,
} from "./stage.ts";
import { UnfitBreaksNotice } from "./unfit-breaks.tsx";

/** What the examination needs next, in words, and the way to do it. */
function NextStep({
  examination,
  me,
  onPublished,
}: {
  readonly examination: ExaminationInFull;
  readonly me: Reach;
  readonly onPublished: () => void;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.examinations;
  const {
    id,
    entries,
    entries_waiting: waiting,
    responses_to_mark: toMark = 0,
    entries_unreleased: unreleased = 0,
  } = examination;
  const path = `/examinations/${id}`;
  const { scopes } = me;
  const writes = scopes.includes("examinations:write");
  const step = (said: ReactNode, to: string, text: string) => (
    <>
      <p className="staff-said">{said}</p>
      <ActionLink to={`${path}${to}`} variant="primary">
        {text}
      </ActionLink>
    </>
  );
  const stage = stageOf(examination);
  // Until it closes, whoever may add candidates to it does so first.
  const adding =
    writes && entries === 0 && examination.state !== "closed"
      ? step(words.nobodyEntered, "/candidates", words.addCandidates)
      : null;
  if (adding !== null && stage !== "draft") {
    return adding;
  }
  switch (stage) {
    case "draft":
      return (
        <>
          {adding}
          {changesWhole(me, examination) ? (
            <Publication examination={examination} onPublished={onPublished} />
          ) : null}
        </>
      );
    case "published":
      return writes
        ? step(words.codesReady(entries), "/access-codes", words.shareCodes)
        : null;
    case "running":
      return needsNobody(examination)
        ? scopes.includes("results:read")
          ? step(words.enterAlone, "/results", words.results)
          : null
        : scopes.includes("invigilation:read")
          ? step(
              waiting === 0 ? (
                words.nobodyWaits
              ) : (
                <Highlight>{words.peopleWait(waiting)}</Highlight>
              ),
              "/invigilation",
              words.openInvigilation,
            )
          : null;
    case "marking":
      return step(words.toMark(toMark), "/marking", words.mark);
    case "scoring": {
      const said = words.cohortRefused(
        areaStrings.results.cohort.refusals[
          examination.cohort_scores_refused ?? "no_completed_attempts"
        ],
      );
      return scopes.includes("results:write") ? (
        step(said, "/cohort-scores", words.cohortScores)
      ) : (
        <p className="staff-said">{said}</p>
      );
    }
    case "releasing":
      return step(
        words.toRelease(unreleased),
        "/results",
        words.lookAndRelease,
      );
    case "done":
      return null;
  }
}

/** Something else of an examination, and where it is. */
interface Place {
  readonly to: string;
  readonly title: string;
  /** What is known of it without opening it. */
  readonly value?: string | number;
}

/** Whether `me` may close or delete `examination`. */
function endsExamination(examination: ExaminationInFull, me: Reach): boolean {
  return examination.state === "closed"
    ? me.scopes.includes("records:delete")
    : changesWhole(me, examination);
}

/**
 * What is seldom done with the examination: another made like it, its close
 * once it is published, its deletion otherwise, and the look at who changed
 * it.
 */
function More({
  examination,
  me,
  onClosed,
}: {
  readonly examination: ExaminationInFull;
  readonly me: Reach;
  readonly onClosed: () => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const ending = useOperation();
  const navigate = useNavigate();
  const say = useToast();
  const { id, state, title } = examination;
  const { scopes } = me;
  const close = async () => {
    const closed = await ending.send("POST", `/v1/examinations/${id}/close`);
    if (closed !== undefined) {
      onClosed();
    }
  };
  const remove = async () => {
    const removed = await ending.send("DELETE", `/v1/examinations/${id}`);
    if (removed !== undefined) {
      say(words.isDeleted(title));
      navigate("/examinations");
    }
  };
  return (
    <>
      <Popover look="text" label={strings.more}>
        {scopes.includes("examinations:write") ? (
          <ActionLink to={`/examinations/new?like=${id}`} variant="text">
            {words.makeLike}
          </ActionLink>
        ) : null}
        {!endsExamination(examination, me) ? null : state === "published" ? (
          <ConfirmedButton
            label={words.close}
            variant="text"
            confirmation={{
              title: words.closeTitle(title),
              consequences: words.closeConsequences,
            }}
            onConfirm={() => {
              // The operation shows a refusal, and never rejects.
              void close();
            }}
          />
        ) : (
          <ConfirmedButton
            label={words.delete}
            variant="text"
            confirmation={{
              title: words.deleteTitle(title),
              consequences:
                state === "closed"
                  ? words.deleteClosedConsequences
                  : words.deleteDraftConsequences,
            }}
            onConfirm={() => {
              // The operation shows a refusal, and never rejects.
              void remove();
            }}
          />
        )}
        {seesChanges(scopes) ? <ChangesLink of={id} /> : null}
      </Popover>
      <RefusalNotice refusal={ending.refusal} />
    </>
  );
}

/**
 * The screen of the examination `id` for `me`; an administrator sees the
 * staff of its rooms too.
 */
export function ExaminationScreen({
  id,
  me,
}: {
  readonly id: string;
  readonly me: Reach;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.examinations;
  const language = useLanguage();
  const say = useToast();
  const { value, tag, refusal, reload, renew } = useLoaded<ExaminationInFull>(
    `/v1/examinations/${id}`,
    { followedAfter: FOLLOWED_AFTER_MILLISECONDS },
  );
  const parent = { to: "/examinations", title: strings.areas.examinations };
  if (value === undefined) {
    return (
      <UnreadPage title={parent.title} parent={parent} refusal={refusal} />
    );
  }
  const {
    title,
    state,
    opens_at: opens,
    closes_at: closes,
    deletes_at: deletesAt,
    entries,
  } = value;
  const stage = stageOf(value);
  const path = `/examinations/${id}`;
  const { scopes } = me;
  const writes = scopes.includes("examinations:write");
  const changes = changesWhole(me, value);
  const isHeld = state !== "draft";
  const places: readonly Place[] = [
    ...(scopes.includes("candidates:read")
      ? [{ to: "/candidates", title: strings.areas.candidates, value: entries }]
      : []),
    ...(writes && isHeld
      ? [{ to: "/access-codes", title: words.accessCodes }]
      : []),
    ...(scopes.includes("invigilation:read") && isHeld
      ? [{ to: "/invigilation", title: areaStrings.invigilation.title }]
      : []),
    ...(scopes.includes("invigilation:read") && state === "closed"
      ? [{ to: "/report", title: areaStrings.report.title }]
      : []),
    ...(scopes.includes("marks:write") && isHeld
      ? [
          {
            to: "/marking",
            title: areaStrings.marking.title,
            ...(value.responses_to_mark === undefined ||
            value.responses_to_mark === 0
              ? {}
              : { value: value.responses_to_mark }),
          },
        ]
      : []),
    ...(scopes.includes("results:read") && isHeld
      ? [{ to: "/results", title: areaStrings.results.title }]
      : []),
    // Who may state cohort scores finds them before the first is stated.
    ...(((value.cohort_scores ?? []).length > 0 &&
      scopes.includes("results:read")) ||
    (changes && scopes.includes("content:read"))
      ? [{ to: "/cohort-scores", title: words.cohortScores }]
      : []),
    ...(changes ? [{ to: "/settings", title: words.settings }] : []),
  ];
  const finish = (said: string) => {
    say(said);
    reload();
    // The control pressed goes with the stage before.
    focusHeading();
  };
  return (
    <Page
      title={title}
      parent={parent}
      lead={
        // The stage changes by the clock too, while the screen is shown.
        <>
          <p role="status">
            {stage === "running"
              ? shownOpening(closes, areaStrings, language)
              : words.stages[stage]}{" "}
            {stage === "running" ? null : shownWindow(opens, closes, language)}
          </p>
          {deletesAt === undefined ? null : (
            <p>{words.isDeletedOn(shownDate(deletesAt, language))}</p>
          )}
        </>
      }
      actions={
        writes || endsExamination(value, me) || seesChanges(scopes) ? (
          <More
            examination={value}
            me={me}
            onClosed={() => {
              finish(words.isClosed(title));
            }}
          />
        ) : undefined
      }
    >
      <RefusalNotice refusal={refusal} />
      {state === "draft" ? (
        <>
          <SharedNotice examination={value} />
          <UnfitBreaksNotice
            examination={value}
            read={{ tag, renew }}
            changes={changes}
            onLater={(end) => {
              finish(words.endsLater(end));
            }}
          />
        </>
      ) : null}
      <div className="staff-step">
        <NextStep
          examination={value}
          me={me}
          onPublished={() => {
            finish(
              entries === 0 ? words.isPublishedForNobody : words.isPublished,
            );
          }}
        />
      </div>
      <Rows<Place>
        label={words.everything}
        rows={places}
        rowKey={(place) => place.to}
      >
        {(place) => (
          <Row
            title={<Link to={`${path}${place.to}`}>{place.title}</Link>}
            value={place.value}
          />
        )}
      </Rows>
      {me.roles.includes("administrator") && state !== "closed" ? (
        <RoomStaff examination={value} />
      ) : null}
    </Page>
  );
}
