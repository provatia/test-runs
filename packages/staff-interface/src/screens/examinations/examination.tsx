/**
 * The screen of an examination: where it stands, the one thing it needs
 * next, the way to everything else of it, and, seldom used, its close, its
 * deletion, and who changed it.
 */
import type {
  Entry,
  ExaminationInFull,
  ObservationCounts,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import type { ListPage } from "../../api/lists.ts";
import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Highlight, Popover, Row, Rows } from "../../components/index.ts";
import { ConfirmedButton } from "../../forms/confirmed-button.tsx";
import { focusHeading } from "../../heading.ts";
import { byName } from "../../language/by-name.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { ChangesLink, seesChanges } from "../../navigation/changes-link.tsx";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { ActionLink, Link, useNavigate } from "../../navigation/routing.tsx";
import { shownDate, shownWindow } from "../../time/shown.ts";
import { useToast } from "../../toast.tsx";
import {
  nameOf,
  OBSERVED_AFTER_MILLISECONDS,
} from "./invigilation/observation.ts";
import { Publication } from "./publication.tsx";
import { changesWhole, coversWhole, type Reach } from "./reach.ts";
import { filled, hoursOf, isDivisible, reportOf } from "./rooms/rooms.ts";
import { WithoutRoom } from "./rooms/without-room.tsx";
import { SharedNotice } from "./shared-items.tsx";
import {
  awaitsCodes,
  FOLLOWED_AFTER_MILLISECONDS,
  needsNobody,
  shownOpening,
  stageOf,
} from "./stage.ts";
import { UnequalPapersNotice } from "./unequal-papers.tsx";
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
  const enters = scopes.includes("entries:write");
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
    enters && entries === 0 && examination.state !== "closed"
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
      return enters
        ? step(words.codesReady(entries), "/access-codes", words.shareCodes)
        : null;
    case "running":
      if (enters && awaitsCodes(examination)) {
        return step(
          words.codesUnused(entries),
          "/access-codes",
          words.shareCodes,
        );
      }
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

/** The most of the absent who are named. */
const NAMED = 10;

/** Who was absent from `examination`, and the way to enter them in another. */
function Absent({
  examination,
  me,
}: {
  readonly examination: ExaminationInFull;
  readonly me: Reach;
}): ReactNode {
  const words = examinationsStrings.useStrings().absences;
  const list = new Intl.ListFormat(useLanguage());
  const { id, entries_absent: count } = examination;
  const reads = me.scopes.includes("candidates:read");
  const { value } = useLoaded<ListPage<Entry>>(
    reads
      ? `/v1/examinations/${id}/entries?state=absent&limit=${String(NAMED)}`
      : undefined,
  );
  const names = value?.data.map(nameOf) ?? [];
  return (
    <div className="staff-step">
      <p className="staff-said">{words.count(count)}</p>
      {names.length === 0 ? null : (
        <p>
          {list.format(
            names.length < count
              ? [...names, words.others(count - names.length)]
              : names,
          )}
        </p>
      )}
      {reads && me.scopes.includes("entries:write") ? (
        <ActionLink to={`/examinations/${id}/absent`}>{words.enter}</ActionLink>
      ) : null}
    </div>
  );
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
 * What the close of the examination `id` does, to how many at this moment:
 * whoever has the test open, on a break and paused as well.
 */
function CloseConsequences({ id }: { readonly id: string }): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { value: counts } = useLoaded<ObservationCounts>(
    `/v1/examinations/${id}/observation/counts`,
    { isAside: true, followedAfter: OBSERVED_AFTER_MILLISECONDS },
  );
  return (
    <>
      <p role="status">
        {words.closeEnds(
          counts && counts.writing + counts.on_break + counts.suspended,
        )}
      </p>
      <p>{words.closeConsequences}</p>
    </>
  );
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
  const { id, state, title, score_reports_issued: reports = 0 } = examination;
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
              consequences: <CloseConsequences id={id} />,
            }}
            onConfirm={close}
          />
        ) : (
          <ConfirmedButton
            label={words.delete}
            variant="text"
            confirmation={{
              title: words.deleteTitle(title),
              consequences:
                state === "closed"
                  ? [
                      words.deleteClosedConsequences,
                      ...(reports === 0 ? [] : [words.deleteReports(reports)]),
                    ].join(" ")
                  : words.deleteDraftConsequences,
            }}
            onConfirm={remove}
          />
        )}
        {seesChanges(scopes) ? <ChangesLink of={id} /> : null}
      </Popover>
      <RefusalNotice refusal={ending.refusal} />
    </>
  );
}

/** The screen of the examination `id` for `me`. */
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
  // Why a change of the draft was refused stays once its notice has gone.
  const changing = useOperation();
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
    entries_absent: absent,
    responses_to_mark: toMark = 0,
    cohort_scores: scores = [],
  } = value;
  const stage = stageOf(value);
  const rooms = value.rooms.length;
  const path = `/examinations/${id}`;
  const { scopes } = me;
  const changes = changesWhole(me, value);
  const isHeld = state !== "draft";
  const places: readonly Place[] = [
    ...(scopes.includes("candidates:read")
      ? [{ to: "/candidates", title: strings.areas.candidates, value: entries }]
      : []),
    ...(changes && state !== "closed"
      ? [
          {
            to: "/rooms",
            title: areaStrings.rooms.title,
            ...(rooms === 0 ? {} : { value: rooms }),
          },
        ]
      : []),
    ...(scopes.includes("entries:write") && isHeld
      ? [{ to: "/access-codes", title: words.accessCodes }]
      : []),
    ...(scopes.includes("invigilation:read") && isHeld
      ? [{ to: "/invigilation", title: areaStrings.invigilation.title }]
      : []),
    ...(!scopes.includes("invigilation:read") || !isHeld
      ? []
      : !coversWhole(me, value)
        ? byName(filled(value), ({ name }) => name, language)
            .filter(
              ({ name }) =>
                state === "closed" ||
                Date.parse(hoursOf(value, name).closes_at) <= Date.now(),
            )
            .map(({ name }) => ({
              to: reportOf(name),
              title: areaStrings.report.heading(name),
            }))
        : state === "closed"
          ? [{ to: reportOf(), title: areaStrings.report.title }]
          : []),
    ...(toMark === 0
      ? []
      : [{ to: "/marking", title: areaStrings.marking.title, value: toMark }]),
    ...(scopes.includes("results:read") && isHeld
      ? [{ to: "/results", title: areaStrings.results.title }]
      : []),
    // The settings lead whoever may state them to the first.
    ...(scores.length > 0 && scopes.includes("results:read")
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
        scopes.includes("examinations:write") ||
        endsExamination(value, me) ||
        seesChanges(scopes) ? (
          <More
            examination={value}
            me={me}
            onClosed={() => finish(words.isClosed(title))}
          />
        ) : undefined
      }
    >
      <RefusalNotice refusal={refusal} />
      <RefusalNotice refusal={changing.refusal} />
      {state === "draft" ? (
        <>
          <SharedNotice examination={value} />
          <UnfitBreaksNotice
            examination={value}
            read={{ tag, renew }}
            moving={changing}
            changes={changes}
            onLater={(end) => finish(words.endsLater(end))}
          />
          <UnequalPapersNotice
            examination={value}
            read={{ tag, renew }}
            evening={changing}
            evens={changes && scopes.includes("content:write")}
            onEvened={() => finish(words.isScoredOutOf100)}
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
      {changes && isDivisible(value) ? (
        <WithoutRoom examination={value} variant="secondary" />
      ) : null}
      {state === "closed" && absent > 0 ? (
        <Absent examination={value} me={me} />
      ) : null}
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
    </Page>
  );
}
