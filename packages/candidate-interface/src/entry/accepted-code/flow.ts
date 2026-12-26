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
import {
  boardOf,
  type End,
  type EndView,
  entryOf,
  type ResultView,
  type StartRefusal,
  type View,
} from "../views.ts";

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
  if (signal.aborted || Date.now() >= Date.parse(opensAt)) {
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

/** Whether `answer` refuses a request as the organisation is suspended. */
function isSuspension(answer: Answer<unknown>): boolean {
  return !answer.ok && answer.problem?.code === "organization_suspended";
}

/**
 * Goes on from `refused`, the answer to a request of `entryToken`: to what the
 * entry reads now, where the refusal says that it has changed, and otherwise
 * to a page that says why nothing is shown and offers to try again, for which
 * the tab keeps the token.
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
  } else {
    show(way, {
      page: isSuspension(refused) ? "serviceSuspended" : "unanswered",
    });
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
function endedTokenView(way: Way, read: EndedEntryToken): View {
  switch (read.ended) {
    case "refused":
      return unadmitted(read);
    case "completed":
      return endView(way, lastEndOf(read), false);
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

/** The entry token the tab keeps, if it keeps one. */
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
  if (results?.ok !== true || results.value.results.length === 0) {
    return {};
  }
  const unopened = way.released?.view.unopened;
  const view = resultView(entry, results.value);
  way.released = { entryToken, view };
  return { earlier: { ...view, unopened } };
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
    // The first request after one without an answer is answered at once, so
    // that the page says no longer than it must that it gets no answer.
    const answer = await way.options.endpoints.follow(
      entryToken,
      unanswered === 0 ? entry.state : undefined,
      signal,
    );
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
 * Takes the attempt of the admitted entry of `entryToken`, once the player
 * has loaded.
 */
async function take(
  way: Way,
  entryToken: string,
  signal: AbortSignal,
): Promise<void> {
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
    show(way, { page: "unanswered" });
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
 * keep or cancel it. The tab keeps the entry token, so that a page loaded
 * again offers it again.
 */
async function offer(
  way: Way,
  entryToken: string,
  end: EndView,
  signal: AbortSignal,
): Promise<void> {
  const offered = await way.options.endpoints.choice(entryToken, signal);
  if (signal.aborted) {
    return;
  }
  if (offered.ok) {
    const { value: choice } = offered;
    show(way, { ...end, endedAt: choice.completed_at, choice });
  } else {
    await goOnFrom(way, entryToken, offered, signal);
  }
}

/**
 * Goes on from `end`, the page shown of the attempt of `entry` that was
 * completed, once the assessment platform has learnt of the completion: to
 * the result to keep or cancel, where the examination offers the choice, to
 * the result it released, or to `end` alone. It then says how the attempt
 * ended as the assessment platform does, which tells a termination by staff
 * from one by the close of the examination.
 */
async function awaitCompletion(
  way: Way,
  entryToken: string,
  entry: CandidateEntry,
  end: EndView,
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
  const completed = entryOf(read);
  const told =
    read?.attempt_end === undefined ? end : { ...end, end: lastEndOf(read) };
  if (completed?.result_choice === "open") {
    way.entry = completed;
    await offer(way, entryToken, told, signal);
  } else if (completed?.results_readable === true) {
    await showReleased(way, entryToken, entry, signal, told);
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
    leave(way, endedTokenView(way, entry));
    return;
  }
  const { result_choice: chosen, results_readable: isReadable } = entry;
  const isClosed = entry.examination_state === "closed";
  const isCompleted = entry.state === "completed";
  if (isCompleted && chosen === "open") {
    await offer(way, entryToken, endView(way, undefined, false), signal);
    return;
  }
  if (isReadable && (isClosed || isCompleted)) {
    await showReleased(way, entryToken, entry, signal);
    return;
  }
  // The close keeps a result whose candidate chose nothing.
  if (
    isCompleted &&
    (chosen === "cancelled" || (chosen === "kept" && !isClosed))
  ) {
    leave(way, { ...endView(way, undefined, false), chosen });
    return;
  }
  if (isClosed) {
    leave(
      way,
      way.view.page === "attempt"
        ? endView(way, lastEndOf(entry), false)
        : { page: "closed", candidatesRead: entry.candidates_read },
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
        await awaitEntry(way, entryToken, entry, signal, (isOffline) => ({
          page: "start",
          entry,
          isOffline,
          isStarting: false,
          refusal: undefined,
        }));
      }
      return;
    case "completed":
      // Until admission ends, the access code of such an entry is refused.
      // The kernel refuses the token of an attempt it completed, which may
      // reach the player before the completion does: whether the last
      // answers were saved is then not known.
      leave(
        way,
        way.view.page === "entry"
          ? { page: "admissionOver" }
          : endView(way, lastEndOf(entry), false),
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
  ["examination_suspended", "suspended"],
  ["examination_settings_refused", "notStarted"],
  ["start_code_wrong", "startCodeWrong"],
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
 * session token.
 */
export async function retake(way: Way): Promise<void> {
  const entryToken = entryTokenOf(way);
  if (entryToken === null) {
    return;
  }
  const signal = begin(way);
  // A tab and its duplicate hold the same entry token, and each that takes
  // the attempt ends the other's candidate session token: only the one the
  // candidate sees does.
  await pause(way, signal, 0);
  if (!signal.aborted) {
    await take(way, entryToken, signal);
  }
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
  const end = {
    ...endView(way, endOf(change), allSaved),
    // Of another end the page may learn long after it, as once it wakes.
    endedAt: change === "ended" ? new Date().toISOString() : undefined,
  };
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
  if (
    entry !== undefined &&
    entryToken !== null &&
    (hasResult || end.end === "terminated")
  ) {
    await awaitCompletion(way, entryToken, entry, end, signal);
  }
}

/**
 * Keeps or cancels the result offered, as `chosen` says, and then says
 * which, with the result where it is kept and released at once.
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
  const { choice: offered, ...end } = view;
  show(way, { ...end, result: "awaited" });
  const made = await way.options.endpoints.choose(
    entryToken,
    [offered.attempt, chosen],
    signal,
  );
  if (signal.aborted) {
    return;
  }
  if (made.ok) {
    const told: EndView = { ...end, chosen };
    const isReleased =
      chosen === "kept" &&
      entry.results_released === "at_completion" &&
      entry.candidates_read !== "nothing";
    if (isReleased) {
      await showReleased(way, entryToken, entry, signal, told);
    } else {
      leave(way, told);
    }
  } else {
    // Chosen in another browser, closed, or not answered.
    await goOnFrom(way, entryToken, made, signal);
  }
}

/**
 * Shows the results again, from a review or a report, or because `unopened`
 * could not be opened: on the page of the entry, read again, where it
 * awaits another attempt, whose token the tab then keeps.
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
    ...(isSuspended ? { isSuspended } : {}),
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
 * Shows the page `pageOf` gives for what `asked` answers with the entry
 * token of the results shown, once `load` has loaded what shows it; or the
 * results, saying that `unopened`, an attempt or a report by its number,
 * could not be opened.
 */
async function openBeside<Value>(
  way: Way,
  unopened: string,
  asked: (entryToken: string, signal: AbortSignal) => Promise<Answer<Value>>,
  load: () => Promise<boolean>,
  pageOf: (value: Value) => View,
): Promise<void> {
  if (way.released === undefined) {
    return;
  }
  const { entryToken } = way.released;
  const signal = begin(way);
  // Pressed again, the control would start anew what is on its way.
  show(way, { page: "reading" });
  const [answer, isLoaded] = await Promise.all([
    asked(entryToken, signal),
    load(),
  ]);
  if (signal.aborted) {
    return;
  }
  if (answer.ok && isLoaded) {
    show(way, pageOf(answer.value));
  } else if (!answer.ok && answer.status === 401) {
    askAnew(way);
  } else {
    await showResults(way, unopened, isSuspension(answer));
  }
}

/** Opens the review of the attempt `attempt` of the results shown. */
export async function review(way: Way, attempt: string): Promise<void> {
  const { endpoints, loadPlayer } = way.options;
  await openBeside(
    way,
    attempt,
    (entryToken, signal) => endpoints.reviewAccess(entryToken, attempt, signal),
    loadPlayer,
    (access) => ({ page: "review", access }),
  );
}

/**
 * The PDF document of the report shown, as `printed` asks for it, or
 * `undefined` where it was not downloaded, which the report's page then says.
 */
export async function downloadReport(
  way: Way,
  printed: ReportDocumentRequest,
): Promise<Blob | undefined> {
  const { released, view } = way;
  if (released === undefined || view.page !== "report") {
    return undefined;
  }
  const signal = begin(way);
  show(way, { ...view, document: "awaited" });
  const answer = await way.options.endpoints.reportDocument(
    released.entryToken,
    view.report.number,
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
  show(way, { ...view, document: answer.ok ? undefined : "failed" });
  return answer.ok ? answer.value : undefined;
}

/** Opens the score report numbered `number` of the results shown. */
export async function openReport(way: Way, number: string): Promise<void> {
  const { endpoints, loadReport } = way.options;
  await openBeside(
    way,
    number,
    (entryToken, signal) => endpoints.report(entryToken, number, signal),
    loadReport,
    (report) => ({ page: "report", report, document: undefined }),
  );
}

/** Goes back to the entry page. */
export function goBack(way: Way): void {
  begin(way);
  ask(way);
}
