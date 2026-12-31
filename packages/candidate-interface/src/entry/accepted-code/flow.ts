/**
 * The steps of a candidate whose access code is accepted, from the page of
 * the entry to the attempt, its end, and its result, loaded with the pages
 * they lead to, so that the entry page loads without them. Each shows a
 * page for whatever the assessment platform answers, and none rejects.
 */
import { pauseBeforeRetry } from "@provatia/kernel-client";
import type {
  Answer,
  CandidateEntry,
  CandidateResults,
  Choice,
  EndedEntryToken,
  ReportDocumentRequest,
} from "@provatia/platform-client";
import type { PositionChange } from "@provatia/player";

import {
  ask,
  askAnew,
  begin,
  ENTRY_TOKEN_KEY,
  follow,
  goOnWith,
  leave,
  read,
  refusalOf,
  show,
  type Way,
} from "../flow.ts";
import { platformNow, retryAfterSeconds } from "../platform-clock.ts";
import {
  boardOf,
  type End,
  type EndView,
  entryOf,
  type ResultView,
  type StartRefusal,
  type View,
} from "../views.ts";
import { askTime } from "./ask-time.ts";

/** The longest that a `Retry-After` adds to a pause, as in the player. */
const MAX_RETRY_AFTER_SECONDS = 60;

/**
 * How soon after a page took the attempt again it loses it to another window
 * that is shown and takes it again too. Chosen, not measured.
 */
const SOON_MILLISECONDS = 5_000;

/** How long a page that stays shown lets the opening time it told stand. */
const DAY_MILLISECONDS = 86_400_000;

/** How an attempt ended that `change`, as the kernel names it, completed. */
function endOf(change: PositionChange): End {
  switch (change) {
    case "time_limit_elapsed":
      return "timeElapsed";
    case "terminated":
      return "terminated";
    case "delivery_ended":
      return "over";
    case "section_cut_short":
      return "cutShort";
    default:
      return "ended";
  }
}

/**
 * How the last attempt ended that `read` says is completed: with its
 * examination, where the assessment platform did not learn how.
 */
function lastEndOf(read: CandidateEntry | EndedEntryToken): End {
  return endOf(read.attempt_end ?? "delivery_ended");
}

/**
 * More than any request takes. One that waits as the page is shown again is
 * given up and sent anew at once: a phone that was locked has ended its
 * connection, and tells the page of it seconds later.
 */
const LATE_MILLISECONDS = 120_000;

/**
 * Resolves once the page is shown and `milliseconds` have passed, such as
 * those before a request that failed is sent again; or at once when `signal`
 * aborts.
 */
function pause(
  way: Way,
  signal: AbortSignal,
  milliseconds: number,
): Promise<void> {
  return new Promise((resolve) => {
    const callOff = way.options.schedule(milliseconds, resolve);
    signal.addEventListener(
      "abort",
      () => {
        callOff();
        resolve();
      },
      { once: true },
    );
  });
}

/**
 * Asks anew when the examination of `accessCode` opens, each time the page is
 * shown again before `opensAt`, the time it told: the examination may have been
 * put off or brought forward while the page slept. Not from that time on, as
 * the entry would then end the page of another computer at which the candidate
 * has entered meanwhile.
 */
export async function followOpening(
  way: Way,
  accessCode: string,
  opensAt: string,
  signal: AbortSignal,
): Promise<void> {
  await pause(way, signal, DAY_MILLISECONDS);
  const hasOpened = () => platformNow() >= Date.parse(opensAt);
  if (!signal.aborted && hasOpened()) {
    // The device's clock may have been set meanwhile.
    await askTime();
  }
  if (signal.aborted || hasOpened()) {
    return;
  }
  const answer = await way.options.endpoints.enter(accessCode, signal);
  if (!answer.ok && refusalOf(answer).reason === "unavailable") {
    await followOpening(way, accessCode, opensAt, signal);
  } else {
    await goOnWith(way, accessCode, answer, signal);
  }
}

/** The page of an attempt that came to the end `end`. */
function endView(way: Way, end: End | undefined, allSaved: boolean): EndView {
  return { page: "end", end, allSaved, entry: way.entry };
}

/** What the end page says of an entry that `read` says was moved. */
function moveOf(
  read: CandidateEntry | EndedEntryToken | undefined,
): Pick<EndView, "end" | "movedTo"> | undefined {
  const movedTo =
    read !== undefined && "ended" in read ? read.moved_to : undefined;
  return movedTo && { end: "moved", movedTo };
}

/**
 * The page of the attempt that `read` says is over: with what its answers came
 * to, where the page showed the attempt until now. The kernel refuses the token
 * of an attempt it completed, which may reach the player before the completion
 * does.
 */
async function endedView(
  way: Way,
  read: CandidateEntry | EndedEntryToken,
): Promise<EndView> {
  const left =
    way.view.page === "attempt" ? await way.leaveAttempt?.() : undefined;
  return {
    ...endView(way, lastEndOf(read), false),
    ...moveOf(read),
    ...left,
  };
}

/**
 * Says that the page could not be loaded, and reads the entry of `entryToken`
 * again after a pause, or as the device comes online, since the time of an open
 * attempt runs meanwhile. The pauses grow until another page is shown: the
 * entry may be answered for while the kernel gives no token. Before each passes
 * the time that the refusal asks to wait.
 */
export function askOn(way: Way, entryToken: string, signal: AbortSignal): void {
  const asked = way.view.page === "unanswered" ? (way.unanswered ?? 0) : 0;
  way.unanswered = asked + 1;
  show(way, { page: "unanswered" });
  const wait = pauseBeforeRetry(
    way.unanswered,
    Math.min(retryAfterSeconds, MAX_RETRY_AFTER_SECONDS),
  );
  void pause(way, signal, wait).then(() =>
    signal.aborted ? undefined : read(way, entryToken, signal),
  );
}

/** Whether `answer` refuses a request as the organisation is suspended. */
function isSuspension(answer: Answer<unknown>): boolean {
  return !answer.ok && answer.problem?.code === "organization_suspended";
}

/**
 * Goes on from `refused`, the answer to a request of `entryToken`: to what the
 * entry reads now, where the refusal says that it has changed, and otherwise
 * to a page that says why nothing is shown and offers to try again, for which
 * the tab keeps the token. Unless the service is suspended, it asks on.
 */
async function goOnFrom(
  way: Way,
  entryToken: string,
  refused: Answer<unknown> & { readonly ok: false },
  signal: AbortSignal,
): Promise<void> {
  if (refused.status === 409) {
    // The entry may be told later, as that the kernel completed its attempt.
    await pause(way, signal, pauseBeforeRetry(1));
  }
  if (signal.aborted) {
    return;
  }
  if (refused.status === 401 || refused.status === 409) {
    await read(way, entryToken, signal);
  } else if (isSuspension(refused)) {
    show(way, { page: "serviceSuspended" });
  } else {
    askOn(way, entryToken, signal);
  }
}

/**
 * The page of an entry that `read` says is not admitted, or was withdrawn:
 * the end of admission refuses every entry that still waits.
 */
function unadmitted(read: CandidateEntry | EndedEntryToken): View {
  return { page: read.admission_closed ? "admissionOver" : "refused" };
}

/** The page of an entry token that ended as `read` says. */
async function endedTokenView(way: Way, read: EndedEntryToken): Promise<View> {
  const { ended, moved_to: to } = read;
  if (to !== undefined && ended !== "completed") {
    return {
      page: "entry",
      refusal: { reason: "moved", title: to.title, opensAt: to.opens_at },
      isEntering: false,
    };
  }
  switch (ended) {
    case "refused":
      return unadmitted(read);
    case "completed":
      return endedView(way, read);
    case "replaced":
      // A tab that shows no page yet does not know whether it waited.
      return {
        page:
          way.view.page === "attempt" || way.view.page === "reading"
            ? "elsewhere"
            : "waitingElsewhere",
      };
  }
}

function entryTokenOf(way: Way): string | null {
  return way.options.storage.getItem(ENTRY_TOKEN_KEY);
}

/** The page of the results of `entry` that `read` holds. */
function resultView(entry: CandidateEntry, read: CandidateResults): ResultView {
  return {
    page: "result",
    name: entry.name,
    read,
    unopened: undefined,
    board: boardOf(entry),
  };
}

/** How often a page asks for a rank still to be computed. */
const RANK_ASKED = 4;

/**
 * Shows the page `pageOf` gives of `view`, results read with `entryToken`,
 * and again as they are read anew while they hold no rank that is still to be
 * computed, which takes 30 seconds at most (`specs/platform/ranks` "Ranks
 * while results change"). One that awaits a mark takes longer, and is not
 * waited for.
 */
async function showRanked(
  way: Way,
  entryToken: string,
  view: ResultView,
  signal: AbortSignal,
  pageOf: (view: ResultView) => View = (shown) => shown,
): Promise<void> {
  let shown = view;
  for (let asked = 0; ; asked += 1) {
    way.released = { entryToken, view: shown };
    leave(way, pageOf(shown));
    const { rank_to_come: isToCome, results } = shown.read;
    if (
      asked === RANK_ASKED ||
      !isToCome ||
      results.some(({ status }) => status !== "final")
    ) {
      return;
    }
    // From 2 to 30 seconds, each about twice the one before.
    await pause(way, signal, pauseBeforeRetry(asked + 3));
    const answer = signal.aborted
      ? undefined
      : await way.options.endpoints.results(entryToken, signal);
    if (signal.aborted || answer?.ok !== true) {
      return;
    }
    shown = { ...shown, read: answer.value };
  }
}

/**
 * The results of the earlier attempts of `entry` released to its candidate,
 * which a page before another attempt shows (`specs/platform/candidate-
 * interface` "Earlier results before another attempt"), and what of them
 * was last asked for and could not be opened; empty where there are none,
 * or they are not read, and `undefined` when `signal` aborts.
 */
async function earlierOf(
  way: Way,
  entryToken: string,
  entry: CandidateEntry,
  signal: AbortSignal,
): Promise<{ readonly earlier?: ResultView } | undefined> {
  const results = entry.results_readable
    ? await way.options.endpoints.results(entryToken, signal)
    : undefined;
  if (signal.aborted) {
    return undefined;
  }
  const last =
    way.released?.entryToken === entryToken ? way.released.view : undefined;
  if (results?.ok === false && last !== undefined) {
    return { earlier: last };
  }
  if (results?.ok !== true || results.value.results.length === 0) {
    return {};
  }
  const view = resultView(entry, results.value);
  way.released = { entryToken, view };
  const { unopened, isSuspended } = last ?? {};
  return { earlier: { ...view, unopened, isSuspended } };
}

/**
 * Asks after `entry`, whose token is `entryToken`, until it reads what
 * `isAwaited` awaits, or the token is refused, and answers with that. Between
 * two requests lies a pause, in which a hidden page waits until it is shown,
 * also after one answered without a change, as by a platform that stops.
 * `onAsked` is told how many requests in a row had no answer, of which
 * `unanswered` came before.
 */
async function followUntil(
  way: Way,
  entryToken: string,
  entry: CandidateEntry,
  signal: AbortSignal,
  isAwaited: (read: CandidateEntry | EndedEntryToken) => boolean,
  onAsked: (unanswered: number) => void = () => undefined,
  unanswered = 0,
): Promise<Answer<CandidateEntry | EndedEntryToken>> {
  for (;;) {
    const asking = new AbortController();
    const giveUp = () => asking.abort();
    signal.addEventListener("abort", giveUp, { once: true });
    const callOff = way.options.schedule(LATE_MILLISECONDS, giveUp);
    // The first request after one without an answer is answered at once, so
    // that the page says no longer than it must that it gets no answer.
    const answer = await way.options.endpoints.follow(
      entryToken,
      unanswered === 0 ? entry.state : undefined,
      asking.signal,
    );
    callOff();
    signal.removeEventListener("abort", giveUp);
    if (asking.signal.aborted && !signal.aborted && !answer.ok) {
      continue;
    }
    if (
      signal.aborted ||
      (answer.ok ? isAwaited(answer.value) : answer.status === 401)
    ) {
      return answer;
    }
    unanswered = answer.ok ? 0 : unanswered + 1;
    onAsked(unanswered);
    await pause(way, signal, pauseBeforeRetry(Math.max(unanswered, 1)));
  }
}

/**
 * Shows the page `pageOf` gives the candidate of `entry`, who waits to be
 * admitted or to press Start, until the entry reads otherwise, as in another
 * state or room, and then the page of what it reads, or until its entry token
 * is refused. A later access code replaces the entry token of such a page.
 * An attempt begun meanwhile is taken where `isStartLost` says that a start of
 * this page had no answer: otherwise a duplicate of its tab began it, and has
 * it.
 */
async function awaitEntry(
  way: Way,
  entryToken: string,
  entry: CandidateEntry,
  signal: AbortSignal,
  pageOf: (isOffline: boolean) => View,
  isStartLost = false,
): Promise<void> {
  const earlier = await earlierOf(way, entryToken, entry, signal);
  if (earlier === undefined) {
    return;
  }
  let isOffline = false;
  const showPage = () => {
    show(way, { ...pageOf(isOffline), ...earlier });
  };
  showPage();
  // The wait covers the download: Start loads a player that has not loaded
  // again, and says so if it does not.
  void way.options.loadPlayer();
  const shown = JSON.stringify(entry);
  const answer = await followUntil(
    way,
    entryToken,
    entry,
    signal,
    (read) => {
      const now = entryOf(read);
      return (
        now?.state !== entry.state ||
        (now.attempt_open && !entry.attempt_open
          ? isStartLost
          : JSON.stringify(now) !== shown)
      );
    },
    (missed) => {
      // One request without an answer is sent again and not told.
      if (isOffline !== missed > 1) {
        isOffline = missed > 1;
        showPage();
      }
    },
    isStartLost ? 1 : 0,
  );
  if (signal.aborted) {
    return;
  }
  if (answer.ok) {
    await follow(way, entryToken, answer.value, signal);
  } else {
    askAnew(way);
  }
}

/**
 * Takes the attempt of the admitted entry of `entryToken`, once the page is
 * shown and the player has loaded. A tab and its duplicate hold the same entry
 * token, and each that takes the attempt ends the other's candidate session
 * token: only the one the candidate sees does. Of two that are both seen, one
 * that keeps losing the attempt pauses first, longer each time, so that the
 * other can open it.
 */
async function take(
  way: Way,
  entryToken: string,
  signal: AbortSignal,
): Promise<void> {
  const { losses = 0 } = way;
  await pause(way, signal, losses === 0 ? 0 : pauseBeforeRetry(losses));
  const [access, isPlayerLoaded] = await Promise.all([
    way.options.endpoints.attemptAccess(entryToken, signal),
    way.options.loadPlayer(),
  ]);
  if (signal.aborted) {
    return;
  }
  if (!access.ok) {
    await goOnFrom(way, entryToken, access, signal);
  } else if (isPlayerLoaded) {
    show(way, { page: "attempt", access: access.value });
  } else {
    askOn(way, entryToken, signal);
  }
}

/**
 * Shows the results of `entry`, released to its candidate, or `end` with
 * them. The tab keeps the entry token in memory alone, for the review of an
 * attempt.
 */
async function showReleased(
  way: Way,
  entryToken: string,
  entry: CandidateEntry,
  signal: AbortSignal,
  end?: EndView,
): Promise<void> {
  const results = await way.options.endpoints.results(entryToken, signal);
  if (signal.aborted) {
    return;
  }
  if (results.ok) {
    const view = resultView(entry, results.value);
    const endedAt = results.value.results.at(-1)?.completed_at ?? end?.endedAt;
    await showRanked(way, entryToken, view, signal, (shown) =>
      end === undefined ? shown : { ...end, endedAt, result: shown },
    );
  } else {
    await goOnFrom(way, entryToken, results, signal);
  }
}

/**
 * Shows `end` with the result of the entry's last attempt and the choice to
 * keep or cancel it, and asks for it again while its scores are given again.
 * The tab keeps the entry token, so that a page loaded again offers it again.
 */
async function offer(
  way: Way,
  entryToken: string,
  end: EndView,
  signal: AbortSignal,
): Promise<void> {
  for (let asked = 0; ; asked += 1) {
    const offered = await way.options.endpoints.choice(entryToken, signal);
    if (signal.aborted) {
      return;
    }
    if (!offered.ok) {
      await goOnFrom(way, entryToken, offered, signal);
      return;
    }
    const { value: choice, tag } = offered;
    show(way, { ...end, endedAt: choice.completed_at, choice, tag });
    if (choice.status !== "awaiting_rescoring") {
      return;
    }
    // From 2 to 30 seconds, each about twice the one before.
    await pause(way, signal, pauseBeforeRetry(asked + 3));
  }
}

/**
 * Goes on from the page of `endNow`, shown of the attempt of `entry` that was
 * completed, once the assessment platform has learnt of the completion: to
 * the result to keep or cancel, where the examination offers the choice, to
 * the result it released, or to that page alone. It then says how the attempt
 * ended as the assessment platform does, which tells a termination by staff
 * from one by the close of the examination, and what follows by the hours that
 * the entry has now.
 */
async function awaitCompletion(
  way: Way,
  entryToken: string,
  entry: CandidateEntry,
  endNow: () => EndView,
  signal: AbortSignal,
): Promise<void> {
  // A close may be told before how it ended the attempt.
  const answer = await followUntil(
    way,
    entryToken,
    entry,
    signal,
    (read) => entryOf(read)?.attempt_open !== true,
  );
  if (signal.aborted) {
    return;
  }
  const read = answer.ok ? answer.value : undefined;
  const completed = entryOf(read) ?? entry;
  // The hours may have been moved since the attempt began.
  way.entry = completed;
  const told = {
    ...endNow(),
    ...(read?.attempt_end === undefined ? {} : { end: lastEndOf(read) }),
    ...moveOf(read),
  };
  if (told.movedTo !== undefined) {
    leave(way, told);
  } else if (completed.result_choice === "open") {
    await offer(way, entryToken, told, signal);
  } else if (completed.results_readable) {
    await showReleased(way, entryToken, completed, signal, told);
  } else {
    leave(way, told);
  }
}

/**
 * Shows the page of the entry `way` holds, whose token is `entryToken`, or
 * of how the token ended, and goes on.
 */
export async function showEntry(
  way: Way,
  entryToken: string,
  signal: AbortSignal,
): Promise<void> {
  const entry = way.entry;
  if (entry === undefined) {
    return;
  }
  if ("ended" in entry) {
    const view = await endedTokenView(way, entry);
    if (!signal.aborted) {
      leave(way, view);
    }
    return;
  }
  const { result_choice: chosen, results_readable: isReadable } = entry;
  const isClosed = entry.examination_state === "closed";
  const isCompleted = entry.state === "completed";
  const isEnded = isClosed || isCompleted;
  const ended =
    way.view.page === "attempt" && isEnded
      ? await endedView(way, entry)
      : undefined;
  if (signal.aborted) {
    return;
  }
  const end = ended ?? endView(way, undefined, false);
  if (isEnded && (chosen === "open" || chosen === "reopened")) {
    await offer(way, entryToken, end, signal);
    return;
  }
  if (isReadable && isEnded) {
    await showReleased(way, entryToken, entry, signal, ended);
    return;
  }
  // The close keeps a result whose candidate chose nothing.
  if (
    isCompleted &&
    (chosen === "cancelled" || (chosen === "kept" && !isClosed))
  ) {
    leave(way, { ...end, chosen });
    return;
  }
  if (isClosed) {
    leave(
      way,
      ended ?? {
        page: "closed",
        candidatesRead: entry.candidates_read,
        isTaken: entry.attempts > 0,
      },
    );
    return;
  }
  switch (entry.state) {
    case "waiting":
      await awaitEntry(way, entryToken, entry, signal, (isOffline) => ({
        page: "waiting",
        entry,
        isOffline,
      }));
      return;
    case "admitted":
      if (entry.attempt_open) {
        await take(way, entryToken, signal);
      } else {
        // The start code typed stays as the entry changes.
        const { startCode } =
          way.view.page === "start" ? way.view : { startCode: undefined };
        await awaitEntry(way, entryToken, entry, signal, (isOffline) => ({
          page: "start",
          entry,
          isOffline,
          isStarting: false,
          refusal: undefined,
          ...(startCode === undefined ? {} : { startCode }),
        }));
      }
      return;
    case "completed":
      // Until admission ends, the access code of such an entry is refused.
      leave(
        way,
        way.view.page === "entry"
          ? { page: "admissionOver" }
          : (ended ?? endView(way, lastEndOf(entry), false)),
      );
      return;
    case "absent":
    case "refused":
    case "withdrawn":
      leave(way, unadmitted(entry));
      return;
  }
}

/** Why a press of Start did not start the attempt, by the problem's code. */
const START_REFUSALS = new Map<string | undefined, StartRefusal>([
  ["examination_settings_refused", "notStarted"],
  ["nothing_presented", "nothingPresented"],
  ["start_code_wrong", "startCodeWrong"],
  // The code alone may be invalid, as one left empty.
  ["invalid_request", "startCodeWrong"],
  ["start_code_not_released", "startCodeNotReleased"],
  ["organization_suspended", "serviceSuspended"],
]);

/**
 * Starts the attempt of the admitted entry shown on the start page, with
 * the start code `startCode` where the examination asks for one, once the
 * player has loaded, so that no time runs on an attempt the page cannot
 * show.
 */
export async function startAttempt(
  way: Way,
  startCode?: string,
): Promise<void> {
  const entryToken = entryTokenOf(way);
  const view = way.view;
  if (entryToken === null || view.page !== "start" || view.isStarting) {
    return;
  }
  const signal = begin(way);
  const typed = startCode === undefined ? view : { ...view, startCode };
  show(way, { ...typed, isStarting: true, refusal: undefined });
  const started = (await way.options.loadPlayer())
    ? await way.options.endpoints.start(entryToken, signal, startCode)
    : undefined;
  if (signal.aborted) {
    return;
  }
  const code = started?.ok === false ? started.problem?.code : undefined;
  if (started === undefined) {
    show(way, { page: "unanswered" });
  } else if (started.ok) {
    show(way, { page: "attempt", access: started.value });
  } else if (code === "admission_closed") {
    leave(way, { page: "admissionOver" });
  } else if (code === "examination_not_open") {
    // The hours of the room were moved, or the candidate to another room.
    askAnew(way, refusalOf(started));
  } else if (started.status === 401 || code === "entry_not_admitted") {
    await read(way, entryToken, signal);
  } else if (code === "examination_suspended") {
    // As the entry reads by now, and until it is resumed.
    const entry = { ...view.entry, examination_suspended: true };
    await awaitEntry(way, entryToken, entry, signal, (isOffline) => ({
      ...typed,
      entry,
      isOffline,
      refusal: undefined,
    }));
  } else {
    const refusal = START_REFUSALS.get(code) ?? "unavailable";
    await awaitEntry(
      way,
      entryToken,
      view.entry,
      signal,
      (isOffline) => ({ ...typed, isOffline, refusal }),
      refusal === "unavailable",
    );
  }
}

/**
 * Takes the attempt again once the kernel has refused its candidate
 * session token. A page that has only just done so reads its entry first,
 * which tells of a readmission before the pause of {@link take}, unless the
 * candidate is at work in it. A press allows one taking without a pause, so
 * that two windows used in turns do not fight over the attempt.
 */
export async function retake(way: Way): Promise<void> {
  const entryToken = entryTokenOf(way);
  const { view, retaking, takenAgainAt = -Infinity, losses = 0 } = way;
  const { hasActed = false } = way;
  // The kernel refuses each request of the page until it has another token.
  const isRetaking = retaking?.view === view && !retaking.signal.aborted;
  if (entryToken === null || (isRetaking && (retaking.isAtOnce || !hasActed))) {
    return;
  }
  const signal = begin(way);
  const isAtOnce =
    hasActed || performance.now() - takenAgainAt >= SOON_MILLISECONDS;
  way.hasActed = false;
  way.retaking = { view, signal, isAtOnce };
  way.losses = isAtOnce ? 0 : losses + 1;
  await (isAtOnce ? take : read)(way, entryToken, signal);
  way.takenAgainAt = performance.now();
}

/**
 * Shows how the attempt ended that `change` completed, with every answer
 * saved or not.
 */
export async function complete(
  way: Way,
  change: PositionChange,
  allSaved: boolean,
): Promise<void> {
  const signal = begin(way);
  const entryToken = entryTokenOf(way);
  const left = allSaved ? undefined : await way.leaveAttempt?.();
  if (signal.aborted) {
    return;
  }
  const now = Date.now();
  // The hour is that of the platform's last answer and what has passed since,
  // which may be an hour and more in which the device's clock was set, so it is
  // told anew once the platform has answered.
  const endNow = () => ({
    ...endView(way, endOf(change), allSaved),
    ...left,
    // Of another end the page may learn long after it, as once it wakes.
    endedAt:
      change === "ended"
        ? new Date(platformNow() - Date.now() + now).toISOString()
        : undefined,
  });
  const end = endNow();
  const entry = entryOf(way.entry);
  const hasResult =
    entry !== undefined &&
    (entry.candidates_may_cancel ||
      (entry.results_released === "at_completion" &&
        entry.candidates_read !== "nothing"));
  if (hasResult && entryToken !== null) {
    show(way, { ...end, result: "awaited" });
  } else {
    leave(way, end);
  }
  if (entry !== undefined && entryToken !== null) {
    await awaitCompletion(way, entryToken, entry, endNow, signal);
  }
}

/**
 * Tells a candidate who chose `chosen` once the examination had closed that
 * the result of the attempt `end` is kept, as the close has it, and shows it
 * where it is released.
 */
async function tellClosed(
  way: Way,
  entryToken: string,
  end: EndView & { readonly entry: CandidateEntry },
  chosen: Choice,
  signal: AbortSignal,
): Promise<void> {
  const answer = await way.options.endpoints.follow(
    entryToken,
    undefined,
    signal,
  );
  if (signal.aborted) {
    return;
  }
  const entry = (answer.ok ? entryOf(answer.value) : undefined) ?? end.entry;
  way.entry = entry;
  const told: EndView = {
    ...end,
    entry,
    chosen: chosen === "kept" ? "kept" : "tooLate",
  };
  if (entry.results_readable) {
    await showReleased(way, entryToken, entry, signal, told);
  } else {
    leave(way, told);
  }
}

/**
 * Keeps or cancels the result offered, as `chosen` says, and then says
 * which, with the result where it is kept and released at once; or offers it
 * again where it is another than the one shown, or about to be.
 */
export async function choose(way: Way, chosen: Choice): Promise<void> {
  const entryToken = entryTokenOf(way);
  const entry = entryOf(way.entry);
  const view = way.view;
  if (
    entryToken === null ||
    entry === undefined ||
    view.page !== "end" ||
    view.choice === undefined
  ) {
    return;
  }
  const signal = begin(way);
  const { choice: offered, tag, ...end } = view;
  show(way, { ...end, result: "awaited" });
  const made = await way.options.endpoints.choose(
    entryToken,
    [offered.attempt, chosen, tag],
    signal,
  );
  if (signal.aborted) {
    return;
  }
  if (made.ok) {
    const told: EndView = { ...end, chosen };
    const isReleased =
      chosen === "kept" &&
      (entry.results_readable ||
        (entry.results_released === "at_completion" &&
          entry.candidates_read !== "nothing"));
    if (isReleased) {
      await showReleased(way, entryToken, entry, signal, told);
    } else {
      leave(way, told);
    }
  } else if (made.problem?.code === "choice_closed") {
    await tellClosed(way, entryToken, { ...end, entry }, chosen, signal);
  } else if (
    made.status === 412 ||
    made.problem?.code === "rescoring_in_progress" ||
    made.problem?.code === "cohort_scoring_in_progress"
  ) {
    const unsaved = made.status === 412 ? "changed" : "scoredAgain";
    await offer(way, entryToken, { ...end, unsaved }, signal);
  } else {
    // Chosen in another browser, or not answered.
    await goOnFrom(way, entryToken, made, signal);
  }
}

/**
 * Shows the results again, from a review, or because that of `unopened` could
 * not be opened: on the page of the entry, read again, where it awaits
 * another attempt, whose token the tab then keeps.
 */
export async function showResults(
  way: Way,
  unopened?: ResultView["unopened"],
  isSuspended = false,
): Promise<void> {
  const { released } = way;
  if (released === undefined) {
    return;
  }
  const signal = begin(way);
  const view = {
    ...released.view,
    unopened,
    isSuspended: isSuspended ? true : undefined,
  };
  if (entryTokenOf(way) === null) {
    await showRanked(way, released.entryToken, view, signal);
    return;
  }
  way.released = { ...released, view };
  show(way, { page: "reading" });
  await read(way, released.entryToken, signal);
}

/**
 * Opens the review of the attempt `attempt` of the results shown, once the
 * player has loaded; or shows the results, saying that it could not be opened.
 */
export async function review(way: Way, attempt: string): Promise<void> {
  if (way.released === undefined) {
    return;
  }
  const { entryToken } = way.released;
  const { endpoints, loadPlayer } = way.options;
  const signal = begin(way);
  // Pressed again, the control would start anew what is on its way.
  show(way, { page: "reading" });
  const [answer, isLoaded] = await Promise.all([
    endpoints.reviewAccess(entryToken, attempt, signal),
    loadPlayer(),
  ]);
  if (signal.aborted) {
    return;
  }
  if (answer.ok && isLoaded) {
    show(way, { page: "review", access: answer.value });
  } else if (!answer.ok && answer.status === 401) {
    askAnew(way);
  } else {
    await showResults(way, attempt, isSuspension(answer));
  }
}

/**
 * Asks for the PDF document of the score report numbered `number` of the
 * results shown, as `printed` says, while what the page awaits, such as an
 * admission, goes on; answers `undefined` where the page is left meanwhile.
 */
export async function downloadReport(
  way: Way,
  number: string,
  printed: ReportDocumentRequest,
): Promise<Answer<Blob> | undefined> {
  const { operation, released } = way;
  if (released === undefined) {
    return undefined;
  }
  const { signal } = operation;
  const answer = await way.options.endpoints.reportDocument(
    released.entryToken,
    number,
    printed,
    signal,
  );
  if (signal.aborted) {
    return undefined;
  }
  if (!answer.ok && answer.status === 401) {
    askAnew(way);
    return undefined;
  }
  return answer;
}

/** Goes back to the entry page. */
export function goBack(way: Way): void {
  begin(way);
  ask(way);
}
