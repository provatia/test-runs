/**
 * Those who need the invigilator, each with the button for it where there is
 * one: of whom nothing is heard, who waits for a CAT engine that fails, whose
 * attempt is paused or goes on at another computer, and who waits to start,
 * the longest first, beside their photo where the organisation holds photos
 * (`specs/platform/staff-interface/invigilation` "Photo beside the waiting
 * entry").
 */
import type { EntryRefusal, ObservedEntry } from "@provatia/platform-client";
import { moveFocus } from "@provatia/tokens/presses";
import {
  memo,
  type ReactNode,
  type SyntheticEvent,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import { type Act, Button, Row, Rows } from "../../../components/index.ts";
import { focusHeading } from "../../../heading.ts";
import { useSteady } from "../../../lists/steady.tsx";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Link } from "../../../navigation/routing.tsx";
import { minutesSince, shownClock, shownMinutes } from "../../../time/shown.ts";
import {
  cutOffSince,
  isComingBack,
  minutesWithoutEngine,
  nameOf,
  referenceOf,
} from "./observation.ts";
import { usePausedWords } from "./paused.ts";
import { Photo } from "./photo.tsx";
import { useQueue } from "./queue.ts";

/** What an invigilator's roles let them do. */
export interface Abilities {
  /** Whether they admit and refuse entries. */
  readonly isAdmitting: boolean;
  /** Whether they pause and resume attempts, give time, and end them. */
  readonly isIntervening: boolean;
  /** Whether they see the photo of each who waits beside them. */
  readonly isShowingPhotos: boolean;
}

/** What each button does, as its endpoint is named, and what it makes of one. */
const SERVICES = {
  admission: "admitted",
  refusal: "refused",
  resumption: "resumed",
} as const;

/** What is done for one who needs the invigilator. */
type Service = keyof typeof SERVICES;

/** Why an operation on everyone left out the entry `refusal` names. */
export function Reason({
  refusal: { reason, detail },
}: {
  readonly refusal: EntryRefusal;
}): ReactNode {
  const { problems } = useStrings();
  return Object.hasOwn(problems, reason) ? (
    <p>{problems[reason as keyof typeof problems]}</p>
  ) : (
    <p lang="en">{detail}</p>
  );
}

/** One who needs the invigilator, or did a moment ago. */
const Need = memo(function Need({
  id,
  entry,
  minutes,
  isServed,
  reason,
  isAdmitting,
  isIntervening,
  isShowingPhotos,
  onServed,
}: Abilities & {
  /** The examination. */
  readonly id: string;
  readonly entry: ObservedEntry;
  /**
   * How long it has waited, for its admission or for an engine, which goes on
   * while nothing else of it does.
   */
  readonly minutes: number;
  /** Whether it needs nobody any more, and so is read no more. */
  readonly isServed: boolean;
  /** Why an admission of everyone left the entry waiting, if it did. */
  readonly reason: EntryRefusal | undefined;
  /** Is given what was done, in words. */
  readonly onServed: (done: string) => void;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.invigilation;
  const language = useLanguage();
  const paused = usePausedWords();
  const serving = useOperation();
  // The observation says so too, up to 2 seconds later.
  const [served, setServed] = useState<{
    readonly entry: ObservedEntry;
    readonly service: Service;
  }>();
  const name = nameOf(entry);
  const reference = referenceOf(entry);
  const isOpen = !isServed && served?.entry !== entry;
  const isWaiting = entry.state === "waiting";
  const isWithoutEngine = minutesWithoutEngine(entry) !== undefined;
  const unheardSince = cutOffSince(entry);
  const warning = useId();
  const endsBreak = !isWaiting && entry.attempt?.break_held === true;

  const serve = async (service: Service) => {
    const done = await serving.send(
      "POST",
      `/v1/examinations/${id}/entries/${entry.id}/${service}`,
      { isAnew: true },
    );
    if (done !== undefined) {
      setServed({ entry, service });
      onServed(
        words.forCandidate(words.served[SERVICES[service]], name, reference),
      );
    }
  };
  const button = (
    service: Service,
    text: string,
    variant: "primary" | "secondary" = "primary",
  ) => (
    <Button
      label={words.forCandidate(text, name, reference)}
      variant={variant}
      describedBy={endsBreak ? warning : undefined}
      onPress={() => serve(service)}
    >
      {text}
    </Button>
  );
  return (
    <Row
      figure={
        // It stays with a row that is served, which keeps its height, and
        // the button of the next stays where it is.
        isShowingPhotos && isWaiting ? (
          <Photo id={id} entry={entry} />
        ) : undefined
      }
      title={
        <Link to={`/examinations/${id}/invigilation/${entry.id}`}>{name}</Link>
      }
      actions={
        !isOpen ? (
          // One a colleague served is no more read, and is not said.
          <span>
            {served === undefined
              ? null
              : words.served[SERVICES[served.service]]}
          </span>
        ) : isWaiting ? (
          isAdmitting && (
            <>
              {button("refusal", words.refuse, "secondary")}
              {button("admission", words.admit)}
            </>
          )
        ) : (
          !isWithoutEngine &&
          unheardSince === undefined &&
          isIntervening &&
          button("resumption", words.resume)
        )
      }
    >
      {reference}
      {entry.room === null ? null : `, ${entry.room}`}
      {!isOpen
        ? null
        : `, ${isComingBack(entry) ? `${paused(entry)}, ` : ""}${
            unheardSince !== undefined
              ? words.isCutOff(shownClock(unheardSince, language))
              : isWithoutEngine
                ? words.awaitsEngine(shownMinutes(minutes, language))
                : !isWaiting
                  ? paused(entry)
                  : minutes === 0
                    ? words.justCame
                    : words.waits(shownMinutes(minutes, language))
          }`}
      {isOpen && isWaiting && entry.attempt !== undefined ? (
        <p>{words.isMoving}</p>
      ) : null}
      {isOpen && endsBreak ? <p id={warning}>{words.breakHeld}</p> : null}
      {/* That an attempt is open is said already. */}
      {isOpen && reason !== undefined && reason.reason !== "attempt_open" ? (
        <Reason refusal={reason} />
      ) : null}
      {/* Who is served needs no other press, though its answer was lost. */}
      {isOpen ? <RefusalNotice refusal={serving.refusal} /> : null}
    </Row>
  );
});

/** How long what is said of the list stays to be read: it is soon untrue. */
const SAID_MILLISECONDS = 10_000;

/**
 * What a screen reader says of the list as it comes, `children`, and says
 * again where the same comes again, as another `number`.
 */
function Announced({
  number,
  children,
}: {
  readonly number: number;
  readonly children: string;
}): ReactNode {
  const [past, setPast] = useState<number>();
  useEffect(() => {
    const timer = setTimeout(() => setPast(number), SAID_MILLISECONDS);
    return () => clearTimeout(timer);
  }, [number]);
  return (
    <p role="status" className="provatia-visually-hidden">
      <span key={number}>{past === number ? null : children}</span>
    </p>
  );
}

/**
 * Those of `entries`, of the examination `id`, that need the invigilator:
 * first those to look at one by one, with a button for those of them who come
 * back to a paused attempt, then those who wait to start, with the button
 * that admits exactly these.
 */
export function Needs({
  id,
  entries,
  left,
  onServed,
  onAdmitAll,
  onAdmitPaused,
  ...abilities
}: Abilities & {
  readonly id: string;
  readonly entries: readonly ObservedEntry[];
  /** Whom the last admission of everyone left waiting, and why. */
  readonly left: readonly EntryRefusal[];
  readonly onServed: () => void;
  /** Admits those who wait to start, as they are shown. */
  readonly onAdmitAll: Act<[shown: readonly ObservedEntry[]]>;
  /** Admits those who come back to a paused attempt, as they are shown. */
  readonly onAdmitPaused: Act<[shown: readonly ObservedEntry[]]>;
}): ReactNode {
  const words = examinationsStrings.useStrings().invigilation;
  const { looked, starting, served: gone, came, onTouch } = useQueue(entries);
  const { isAdmitting, isIntervening, isShowingPhotos } = abilities;
  const [list, leaveOut] = useSteady<HTMLDivElement>();
  const [servedLast, setServedLast] = useState({ number: 0, done: "" });
  const served = useCallback(
    (done: string) => {
      setServedLast(({ number }) => ({ number: number + 1, done }));
      onServed();
    },
    [onServed],
  );

  /**
   * The control used last, while the focus is not elsewhere, with its row,
   * which the button that admits everyone has none of.
   */
  const used = useRef<{
    readonly control: Element;
    readonly row: Element | null;
  }>(null);
  const use = ({ target }: SyntheticEvent) => {
    const control =
      target instanceof Element ? target.closest("a, button") : null;
    used.current = control && { control, row: control.closest("li") };
  };
  // A button goes as its candidate is served, by whoever, and the focus goes
  // on to the next who needs the invigilator, but not for who has gone on
  // meanwhile, as to the search: to their name, since the invigilator looks
  // at a candidate before admitting them.
  useLayoutEffect(() => {
    if (used.current === null || used.current.control.isConnected) {
      return;
    }
    const { row } = used.current;
    used.current = null;
    if (document.activeElement !== document.body) {
      return;
    }
    const rows = [...(list.current?.querySelectorAll("li") ?? [])];
    const place = rows.findIndex((each) => each === row);
    const next = [...rows.slice(place + 1), ...rows.slice(0, place + 1)]
      .filter((each) => each.querySelector('[data-variant="primary"]') !== null)
      .flatMap((each) => each.querySelector<HTMLElement>("a") ?? [])[0];
    if (next === undefined) {
      focusHeading();
    } else {
      moveFocus(() => next.focus({ preventScroll: true }));
    }
  });
  const row = useCallback(
    (entry: ObservedEntry) => (
      <Need
        id={id}
        entry={entry}
        minutes={
          entry.waiting_began_at === undefined
            ? (minutesWithoutEngine(entry) ?? 0)
            : minutesSince(entry.waiting_began_at)
        }
        isServed={gone.has(entry.id)}
        reason={left.find((refusal) => refusal.entry === entry.id)}
        isAdmitting={isAdmitting}
        isIntervening={isIntervening}
        isShowingPhotos={isShowingPhotos}
        onServed={served}
      />
    ),
    [id, gone, left, isAdmitting, isIntervening, isShowingPhotos, served],
  );
  const group = (label: string, rows: readonly ObservedEntry[]) =>
    rows.length === 0 ? null : (
      <>
        {/* Those who wait to start need no name while they are alone. */}
        {looked.length === 0 ? null : <h2>{label}</h2>}
        {rows.some((entry) => cutOffSince(entry) !== undefined) ? (
          <p>{words.cutOffHelp}</p>
        ) : null}
        {rows.some((entry) => minutesWithoutEngine(entry) !== undefined) ? (
          <p>{words.engineFails}</p>
        ) : null}
        <Rows label={label} rows={rows} rowKey={({ id }) => id}>
          {row}
        </Rows>
      </>
    );
  const admitTogether = (
    label: (count: number) => string,
    those: readonly ObservedEntry[],
    onAdmit: Act<[shown: readonly ObservedEntry[]]>,
  ) => {
    const admissible = those.filter((entry) => !gone.has(entry.id));
    return isAdmitting && admissible.length > 1 ? (
      <Button
        onPress={() => {
          onAdmit(admissible);
        }}
      >
        {label(admissible.length)}
      </Button>
    ) : null;
  };
  return (
    <>
      <Announced number={came.number}>
        {came.entries
          .map((entry) => words.came(nameOf(entry), referenceOf(entry)))
          .join(" ")}
      </Announced>
      {/* The focus goes on to the next, so what was done is said. */}
      <Announced number={servedLast.number}>{servedLast.done}</Announced>
      {looked.length + starting.length === 0 ? null : (
        <div
          ref={list}
          className="staff-needs"
          onPointerMove={onTouch}
          onPointerDown={onTouch}
          onKeyDown={onTouch}
          onFocus={use}
          onBlur={() => {
            used.current = null;
          }}
          onClickCapture={(event) => {
            // Safari gives the focus to no button that a pointer presses.
            use(event);
            leaveOut(event);
          }}
        >
          {group(words.lookAtEach, looked)}
          {admitTogether(
            words.admitPaused,
            looked.filter(isComingBack),
            onAdmitPaused,
          )}
          {group(words.waitingToStart, starting)}
          {admitTogether(words.admitEveryone, starting, onAdmitAll)}
        </div>
      )}
    </>
  );
}
