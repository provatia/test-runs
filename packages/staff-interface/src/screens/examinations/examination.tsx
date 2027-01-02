/**
 * The screen of an examination: where it stands, the one thing it needs
 * next, the way to everything else of it, and, seldom used, its close, its
 * deletion, and who changed it.
 */
import type { Entry, ExaminationInFull } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { request } from "../../api/api.ts";
import type { ListPage } from "../../api/lists.ts";
import { useLoaded } from "../../api/loading.ts";
import { type Read, useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Highlight, Popover, Row, Rows } from "../../components/index.ts";
import {
  type Confirmation,
  ConfirmedButton,
} from "../../forms/confirmed-button.tsx";
import { focusHeading } from "../../heading.ts";
import { byName } from "../../language/by-name.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { ChangesLink, seesChanges } from "../../navigation/changes-link.tsx";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { ActionLink, Link, useNavigate } from "../../navigation/routing.tsx";
import { currentTime } from "../../time/current.ts";
import { shownAt, shownDate } from "../../time/shown.ts";
import { useToast } from "../../toast.tsx";
import { type Closing, StillTaking, useClose } from "./closing.tsx";
import { nameOf } from "./invigilation/observation.ts";
import { OutagesNotice } from "./outages.tsx";
import { Publication } from "./publication.tsx";
import { changesWhole, isUnassigned, type Reach } from "./reach.ts";
import { PrintedBefore } from "./rooms/printed-before.tsx";
import { CorrectedSince } from "./results/not-taken-over.tsx";
import { filled, hoursOf, isDivisible, reportOf } from "./rooms/rooms.ts";
import { WithoutRoom } from "./rooms/without-room.tsx";
import { TestNotice } from "./shared-items.tsx";
import {
  FOLLOWED_AFTER_MILLISECONDS,
  needsKeysChecked,
  needsNobody,
  shownOpening,
  shownOpenTimes,
  shownResults,
  stageOf,
} from "./stage.ts";
import { UnequalPapersNotice } from "./unequal-papers.tsx";
import { CutShortNotice } from "./cut-short.tsx";

/** Whether `me` may close or delete `examination`. */
function endsExamination(examination: ExaminationInFull, me: Reach): boolean {
  return examination.state === "closed"
    ? me.scopes.includes("records:delete")
    : changesWhole(me, examination);
}

/** What the examination needs next, in words, and the way to do it. */
function NextStep({
  examination,
  read,
  me,
  onPublished,
  ...closing
}: Closing & {
  readonly examination: ExaminationInFull;
  /** What its publication is of. */
  readonly read: Read;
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
  const checkKeys = () =>
    step(
      <Highlight>
        {words.keysInDoubt(examination.keys_in_doubt ?? 0)}
      </Highlight>,
      "/results",
      words.checkKeys,
    );
  const stage = stageOf(examination);
  if (isUnassigned(me, examination) && examination.state !== "closed") {
    return <p className="staff-said">{areaStrings.invigilation.askForRoom}</p>;
  }
  // Until it closes, whoever may add candidates to it does so first.
  const adding =
    enters && entries === 0 && examination.state !== "closed"
      ? step(
          examination.covers_every_entry
            ? words.nobodyEntered
            : words.nobodyInRoom,
          "/candidates",
          words.addCandidates,
        )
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
            <Publication
              examination={examination}
              read={read}
              onPublished={onPublished}
            />
          ) : null}
        </>
      );
    case "published":
      return enters
        ? step(words.codesReady(entries), "/access-codes", words.shareCodes)
        : null;
    case "running":
      if (Date.parse(examination.closes_at) <= currentTime()) {
        return scopes.includes("invigilation:read") ? (
          <StillTaking
            examination={examination}
            mayClose={endsExamination(examination, me)}
            {...closing}
          />
        ) : null;
      }
      if (enters && !examination.codes_used) {
        return step(
          words.codesUnused(entries),
          "/access-codes",
          words.shareCodes,
        );
      }
      if (needsKeysChecked(examination)) {
        return checkKeys();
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
        shownResults(examination, areaStrings),
        "/results",
        words.lookAndRelease,
      );
    case "checking":
      return checkKeys();
    case "awaiting":
      return (
        <p className="staff-said">{shownResults(examination, areaStrings)}</p>
      );
    case "done":
      return null;
  }
}

/** The most of the absent who are named. */
const NAMED = 10;

/** Who did not take `examination`, and the way to enter them in another. */
function Absent({
  examination,
  me,
}: {
  readonly examination: ExaminationInFull;
  readonly me: Reach;
}): ReactNode {
  const words = examinationsStrings.useStrings().absences;
  const list = new Intl.ListFormat(useLanguage());
  const { id, entries_not_taken: count } = examination;
  const reads = me.scopes.includes("candidates:read");
  const those = (state: Entry["state"]) =>
    reads
      ? `/v1/examinations/${id}/entries?state=${state}&limit=${String(NAMED)}`
      : undefined;
  const { value: neverCame } = useLoaded<ListPage<Entry>>(those("absent"));
  const { value: notAdmitted } = useLoaded<ListPage<Entry>>(those("refused"));
  const names =
    neverCame === undefined || notAdmitted === undefined
      ? []
      : [...neverCame.data, ...notAdmitted.data].slice(0, NAMED).map(nameOf);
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

/**
 * What is seldom done with the examination: another made like it, its close
 * once it is published, its deletion otherwise, and the look at who changed
 * it.
 */
function More({
  examination,
  read,
  me,
  onClosed,
}: {
  readonly examination: ExaminationInFull;
  readonly read: Read;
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
  const path = `/v1/examinations/${id}`;
  const remove = async () => {
    const removed = await ending.send("DELETE", path, { changes: read });
    if (removed !== undefined) {
      say(words.isDeleted(title));
      navigate("/examinations");
    }
  };
  const close = useClose(examination, { closing: ending, onClosed });
  /** What is asked of a draft with `entries` candidates. */
  const askingOfDraft = (entries: number): Confirmation => ({
    title: words.deleteTitle(title),
    consequences: words.deleteDraftConsequences(entries),
    readAgain: async () => {
      const now = await request<ExaminationInFull>("GET", path);
      if (!now.ok) {
        return now;
      }
      // The platform refuses the deletion of one published since.
      return now.value.state !== "draft" || now.value.entries === entries
        ? true
        : askingOfDraft(now.value.entries);
    },
  });
  const deletion = {
    label: words.delete,
    confirmation:
      state === "closed"
        ? {
            title: words.deleteTitle(title),
            consequences: [
              words.deleteClosedConsequences,
              ...(reports === 0 ? [] : [words.deleteReports(reports)]),
            ].join(" "),
          }
        : askingOfDraft(examination.entries),
    onConfirm: remove,
  };
  return (
    <>
      <Popover look="text" label={strings.more}>
        {scopes.includes("examinations:write") ? (
          <ActionLink to={`/examinations/new?like=${id}`} variant="text">
            {words.makeLike}
          </ActionLink>
        ) : null}
        {endsExamination(examination, me) ? (
          // One button, so that a question that is open stays while a
          // colleague closes the examination.
          <ConfirmedButton
            variant="text"
            {...(state === "published" ? close : deletion)}
          />
        ) : null}
        {seesChanges(scopes) ? <ChangesLink of={id} /> : null}
      </Popover>
      <RefusalNotice
        refusal={ending.refusal}
        rules={{ precondition_failed: strings.problems.examination_changed }}
      />
    </>
  );
}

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
  // Why a change of the draft, or the close, was refused stays once the notice
  // or the step it came from has gone.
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
    closes_at: closes,
    ends_at: end,
    deletes_at: deletesAt,
    entries,
    entries_not_taken: absent,
    responses_to_mark: toMark = 0,
    marked: isMarked = false,
    cohort_scores: scores = [],
  } = value;
  const stage = stageOf(value);
  const rooms = value.rooms.length;
  const path = `/examinations/${id}`;
  const { roles, scopes } = me;
  const changes = changesWhole(me, value);
  const isHeld = state !== "draft";
  // Of a release that staff have still to make, its dialog says it.
  const isReleased =
    value.results_released === "at_completion" ||
    value.first_released_at !== undefined;
  const places: readonly Place[] = [
    ...(scopes.includes("candidates:read")
      ? [
          {
            to: "/candidates",
            title: strings.areas.candidates,
            ...(isUnassigned(me, value) ? {} : { value: entries }),
          },
        ]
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
      : !value.covers_every_entry
        ? byName(filled(value), ({ name }) => name, language)
            .filter(
              ({ name }) =>
                state === "closed" ||
                Date.parse(hoursOf(value, name).closes_at) <= currentTime(),
            )
            .map(({ name }) => ({
              to: reportOf(name),
              title: areaStrings.report.heading(name),
            }))
        : state === "closed"
          ? [{ to: reportOf(), title: areaStrings.report.title }]
          : []),
    ...(toMark > 0
      ? [{ to: "/marking", title: areaStrings.marking.title, value: toMark }]
      : // An administrator sees the markers beside each other there.
        isMarked && roles.includes("administrator")
        ? [{ to: "/marking", title: areaStrings.marking.title }]
        : []),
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
  const onClosed = () => finish(words.isClosed(title));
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
            {stage === "running"
              ? null
              : shownOpenTimes(value, areaStrings, language)}
          </p>
          {end === undefined || state === "closed" ? null : (
            <p>{words.everyoneStops(shownAt(end, language))}</p>
          )}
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
            read={{ tag, renew }}
            me={me}
            onClosed={onClosed}
          />
        ) : undefined
      }
    >
      <RefusalNotice refusal={refusal} />
      <RefusalNotice refusal={changing.refusal} />
      <OutagesNotice examination={value} />
      <PrintedBefore to={`${path}/access-codes`} count={entries} />
      {state === "draft" ? (
        <>
          <TestNotice
            examination={value}
            read={{ value, tag, renew }}
            giving={changing}
            changes={changes}
            corrects={scopes.includes("content:write")}
            onGiven={finish}
          />
          <UnequalPapersNotice
            examination={value}
            read={{ value, tag, renew }}
            evening={changing}
            changes={changes}
            evens={changes && scopes.includes("content:write")}
            onEvened={() => finish(words.isScoredOutOf100)}
          />
        </>
      ) : scopes.includes("results:write") &&
        (state === "published" || isReleased) ? (
        <CorrectedSince id={id} scopes={scopes} />
      ) : null}
      {state === "closed" ? null : (
        <CutShortNotice
          examination={value}
          read={{ value, tag, renew }}
          moving={changing}
          changes={changes}
          onLater={(later) => finish(words.everyoneStops(later))}
        />
      )}
      <div className="staff-step">
        <NextStep
          examination={value}
          read={{ value, tag, renew }}
          me={me}
          closing={changing}
          onClosed={onClosed}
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
