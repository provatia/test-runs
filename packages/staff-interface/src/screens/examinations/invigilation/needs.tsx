/**
 * Those who need the invigilator, each with the button for it: whose attempt
 * is paused or goes on at another computer, and who waits to start, the
 * longest first, beside their photo where the organisation holds photos
 * (`specs/platform/staff-interface` "Photo beside the waiting entry").
 */
import type { EntryRefusal, ObservedEntry } from "@provatia/platform-client";
import { moveFocus } from "@provatia/tokens/presses";
import {
  memo,
  type ReactNode,
  useCallback,
  useLayoutEffect,
  useState,
} from "react";

import { useOperation } from "../../../api/operation.ts";
import { RefusalNotice } from "../../../api/refusal.tsx";
import {
  Button,
  focusHeading,
  Portrait,
  Row,
  Rows,
} from "../../../components/index.ts";
import { minutesSince, shownMinutes } from "../../../language/time.ts";
import { useSteady } from "../../../lists/steady.tsx";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import { Link } from "../../../navigation/routing.tsx";
import { nameOf, referenceOf } from "./observation.ts";
import { isNeeding, isStarting, useQueue } from "./queue.ts";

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
  /** Whether it needs nobody any more, and so is read no more. */
  readonly isServed: boolean;
  /** Why an admission of everyone left the entry waiting, if it did. */
  readonly reason: EntryRefusal | undefined;
  /** Is given the entry served, and what was done, in words. */
  readonly onServed: (entry: string, done: string) => void;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.invigilation;
  const language = useLanguage();
  const serving = useOperation();
  // The observation says so too, up to 2 seconds later.
  const [served, setServed] = useState<{
    readonly entry: ObservedEntry;
    readonly service: Service;
  }>();
  const name = nameOf(entry);
  const reference = referenceOf(entry);
  const isOpen = !isServed && isNeeding(entry) && served?.entry !== entry;
  const isWaiting = entry.state === "waiting";
  const minutes =
    entry.waiting_began_at === undefined
      ? 0
      : minutesSince(entry.waiting_began_at);

  const serve = async (service: Service) => {
    const done = await serving.send(
      "POST",
      `/v1/examinations/${id}/entries/${entry.id}/${service}`,
      { isAnew: true },
    );
    if (done !== undefined) {
      setServed({ entry, service });
      onServed(
        entry.id,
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
      onPress={() => {
        // The operation shows a refusal, and never rejects.
        void serve(service);
      }}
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
          <Portrait
            src={`/v1/examinations/${id}/entries/${entry.id}/photo`}
            alt={words.photo}
            missingText={words.noPhoto}
          />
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
          isIntervening && button("resumption", words.resume)
        )
      }
    >
      {reference}
      {entry.room === null
        ? null
        : `, ${areaStrings.examinations.inRoom(entry.room)}`}
      {!isOpen
        ? null
        : `, ${
            !isWaiting
              ? words.isPaused
              : minutes === 0
                ? words.justCame
                : words.waits(shownMinutes(minutes, language))
          }`}
      {!isOpen ? null : isWaiting && entry.attempt !== undefined ? (
        <p>{words.isMoving}</p>
      ) : reason === undefined ? null : (
        <Reason refusal={reason} />
      )}
      <RefusalNotice refusal={serving.refusal} />
    </Row>
  );
});

/**
 * Those of `entries`, of the examination `id`, that need the invigilator:
 * first those to look at one by one, then those who wait to start, with the
 * button that admits exactly these.
 */
export function Needs({
  id,
  entries,
  left,
  onServed,
  onAdmitAll,
  ...abilities
}: Abilities & {
  readonly id: string;
  readonly entries: readonly ObservedEntry[];
  /** Whom the last admission of everyone left waiting, and why. */
  readonly left: readonly EntryRefusal[];
  readonly onServed: () => void;
  /** Admits those who wait to start, as they are shown. */
  readonly onAdmitAll: (shown: readonly ObservedEntry[]) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().invigilation;
  const { looked, starting, served: gone, came, onTouch } = useQueue(entries);
  const { isAdmitting, isIntervening, isShowingPhotos } = abilities;
  const [list, leaveOut] = useSteady<HTMLDivElement>();
  const [servedLast, setServedLast] = useState<{
    readonly entry: string;
    readonly done: string;
  }>();

  // The button pressed goes with what it did, and the focus goes on to the
  // next who needs the invigilator, but not for who has gone on meanwhile, as
  // to the search: to their name, since the invigilator looks at a candidate
  // before admitting them.
  useLayoutEffect(() => {
    if (servedLast === undefined || document.activeElement !== document.body) {
      return;
    }
    const items = [...(list.current?.querySelectorAll("li") ?? [])];
    const place = items.findIndex((item) =>
      item.querySelector("a")?.href.endsWith(servedLast.entry),
    );
    const next = [...items.slice(place + 1), ...items.slice(0, place)]
      .filter((item) => item.querySelector('[data-variant="primary"]') !== null)
      .flatMap((item) => item.querySelector<HTMLElement>("a") ?? [])[0];
    if (next === undefined) {
      focusHeading();
    } else {
      moveFocus(() => {
        next.focus({ preventScroll: true });
      });
    }
  }, [servedLast, list]);
  const served = useCallback(
    (entry: string, done: string) => {
      setServedLast({ entry, done });
      onServed();
    },
    [onServed],
  );
  const row = useCallback(
    (entry: ObservedEntry) => (
      <Need
        id={id}
        entry={entry}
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
        <Rows label={label} rows={rows} rowKey={({ id }) => id}>
          {row}
        </Rows>
      </>
    );
  const admissible = starting.filter(
    (entry) => !gone.has(entry.id) && isStarting(entry),
  );
  return (
    <>
      <p role="status" className="provatia-visually-hidden">
        {came
          .map((entry) => words.came(nameOf(entry), referenceOf(entry)))
          .join(" ")}
      </p>
      {/* The focus goes on to the next, so what was done is said. */}
      <p role="status" className="provatia-visually-hidden">
        {servedLast?.done}
      </p>
      {looked.length + starting.length === 0 ? null : (
        <div
          ref={list}
          className="staff-needs"
          onPointerMove={onTouch}
          onPointerDown={onTouch}
          onKeyDown={onTouch}
          onClickCapture={leaveOut}
        >
          {group(words.lookAtEach, looked)}
          {group(words.waitingToStart, starting)}
          {isAdmitting && admissible.length > 1 ? (
            <Button
              onPress={() => {
                onAdmitAll(admissible);
              }}
            >
              {words.admitEveryone(admissible.length)}
            </Button>
          ) : null}
        </div>
      )}
    </>
  );
}
