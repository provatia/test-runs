/**
 * How access codes are handed over: as a link, copied, and as slips, printed
 * and cut, each with whose it is, the examination, the room, the groups, the
 * address, the code, and, where the organisation holds photos, the
 * candidate's: of every code of an examination, or of those that entering or
 * moving a candidate has just given.
 */
import type {
  DisclosedAccessCode,
  ExaminationInFull,
  Me,
} from "@provatia/platform-client";
import {
  Fragment,
  memo,
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";

import { useRead } from "../../api/reads.tsx";
import { copyText } from "../../clipboard.ts";
import { Button, Modal } from "../../components/index.ts";
import { byName } from "../../language/by-name.ts";
import { grouped } from "../../language/grouped.ts";
import { importedOnce } from "../../locales/imported-once.ts";
import type { Language } from "../../locales/locale.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { useStableCallback } from "../../stable-callback.ts";
import { currentTime } from "../../time/current.ts";
import { printedMoment, printedWindow } from "../../time/shown.ts";
import { DAY_MILLISECONDS } from "../../time/units.ts";
import { useToast } from "../../toast.tsx";
import { type Hours } from "./rooms/rooms.ts";

/**
 * Whom `code` is for: the candidate's name, or, where the platform gives
 * none, as to a credential that reads no candidate record, the entry's
 * number, by `numbered`.
 */
export function holderOf(
  code: DisclosedAccessCode,
  numbered: (number: number) => string,
): string {
  return code.name ?? numbered(code.entry_number ?? 0);
}

/**
 * `codes` in the order a room hands them out: by the candidates'
 * references where they are named, and by entry number otherwise.
 */
export function handedOut(
  codes: readonly DisclosedAccessCode[],
  language: Language,
): readonly DisclosedAccessCode[] {
  return byName(
    codes,
    (code) => code.reference ?? String(code.entry_number ?? 0),
    language,
  );
}

/**
 * What copies the link that enters with a code, and says whose it was, or
 * that the browser did not let it.
 */
export function useCopyLink(): (code: DisclosedAccessCode) => Promise<void> {
  const words = examinationsStrings.useStrings().examinations;
  const say = useToast();
  return useStableCallback(async (code: DisclosedAccessCode) => {
    const isCopied = await copyText(code.entry_url);
    say(
      isCopied
        ? words.linkCopied(holderOf(code, words.entryNumbered))
        : words.linkNotCopied,
    );
  });
}

/**
 * How long before an examination opens its candidates' photos are printed
 * on their slips: 24 hours, from when the API returns them.
 */
const PHOTOS_BEFORE_OPENING_MILLISECONDS = DAY_MILLISECONDS;

/**
 * How long a print waits for the next photo, or for what draws the QR codes:
 * an image the browser asks for has no time limit of its own, so one that gets
 * no answer would hold the print for good. A photo of a few tens of kilobytes
 * comes well within it on a slow connection.
 */
const WAIT_MILLISECONDS = 10_000;

/** What draws the QR codes, which loads as slips are first shown. */
const qrCodes = importedOnce(() => import("../../qr-code.ts"));

/** What a slip says of its candidate's photo. */
type SlipPhoto =
  /** Nothing: the organisation holds no photos, or none is printed any more. */
  | { readonly is: "none" }
  /** When the photo is printed, which is not yet, or not by this person. */
  | { readonly is: "later"; readonly note: string }
  /** The photo, read as it is printed, since each read of it is recorded. */
  | { readonly is: "printed"; readonly path: (entry: string) => string };

/** What the slips of `examination` say of the photos, printed by `me`. */
export function useSlipPhoto(
  examination: ExaminationInFull | undefined,
  me: Me,
): SlipPhoto {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  if (
    examination === undefined ||
    examination.state === "closed" ||
    !me.photos_held
  ) {
    return { is: "none" };
  }
  const { id, opens_at: opens } = examination;
  const from = new Date(
    Date.parse(opens) - PHOTOS_BEFORE_OPENING_MILLISECONDS,
  ).toISOString();
  return me.scopes.includes("admission:write") &&
    currentTime() >= Date.parse(from)
    ? {
        is: "printed",
        path: (entry) => `/v1/examinations/${id}/entries/${entry}/photo`,
      }
    : {
        is: "later",
        note: words.photoPrintedFrom(printedMoment(from, language)),
      };
}

/**
 * Prints the page as it is after what calls this, once each image of `slips`
 * is drawn: a print waits for none, and Firefox and Safari draw one of a data
 * URL, as a QR code is, a moment after it has come to the page.
 */
async function printDrawn(slips: HTMLElement | null): Promise<void> {
  const images = [...(slips?.querySelectorAll("img") ?? [])];
  await Promise.allSettled(
    images.filter(({ complete }) => !complete).map((image) => image.decode()),
  );
  window.print();
}

/** The address at which candidates enter their codes, as a person types it. */
export function entryAddress(): string {
  return new URL("/candidate/", window.location.href).href;
}

/**
 * The slip of `held`: whose it is, the room, the groups, the examination, the
 * address, the code, a QR code that opens the address with the code, and the
 * photo. It stays as it is while the photos of the others come.
 */
const Slip = memo(function Slip({
  held,
  title,
  opensAt,
  closesAt,
  draw,
  photo,
  isPhotoAwaited,
  note,
  onPhoto,
}: {
  readonly held: DisclosedAccessCode;
  readonly title: string;
  readonly opensAt: string;
  readonly closesAt: string;
  /** What draws the QR code, once it has loaded. */
  readonly draw: ((text: string) => string) | undefined;
  /** The address of the photo, if it is to be on the slip. */
  readonly photo: string | undefined;
  readonly isPhotoAwaited: boolean;
  /** What the slip says in the place of the photo, if anything. */
  readonly note: string | undefined;
  /** Is told whether the photo has come. */
  readonly onPhoto: (entry: string, hasCome: boolean) => void;
}): ReactNode {
  const areaStrings = examinationsStrings.useStrings();
  const { entryNumbered, slipGroups, slipRoom, slipTimes } =
    areaStrings.examinations;
  const when = printedWindow(opensAt, closesAt, useLanguage());
  const { entry, reference, room, groups = [] } = held;
  const { access_code: code, entry_url: link } = held;
  return (
    <li>
      <span className="staff-slip-images">
        {photo === undefined ? null : (
          <img
            className="staff-slip-photo"
            // Nothing on the screen shows a slip, so that a lazy one is read
            // as the browser's own menu prints it.
            loading={isPhotoAwaited ? "eager" : "lazy"}
            src={photo}
            alt={areaStrings.invigilation.photo}
            onLoad={() => onPhoto(entry, true)}
            onError={() => onPhoto(entry, false)}
          />
        )}
        {draw === undefined ? null : <img src={draw(link)} alt="" />}
      </span>
      <div>
        <strong>{holderOf(held, entryNumbered)}</strong>
        {reference === undefined ? null : <span>{reference}</span>}
        {room === null ? null : <span>{slipRoom(room)}</span>}
        {groups.length === 0 ? null : (
          <span>{slipGroups(groups.join(", "))}</span>
        )}
        <span>{title}</span>
        <span>{when.day}</span>
        <strong>{slipTimes(when.from, when.to)}</strong>
        <code>{grouped(code)}</code>
        <span>
          {/* Nobody types the scheme, which a browser adds. */}
          {entryAddress()
            .replace(/^https?:\/\//, "")
            .split(/(?<=\/)/)
            .map((part, index) => (
              <Fragment key={index}>
                {part}
                <wbr />
              </Fragment>
            ))}
        </span>
        {note === undefined ? null : <span>{note}</span>}
      </div>
    </li>
  );
});

/**
 * The printed slips of `codes`, one for each candidate, with the photo as
 * `photo` says. While `isPrinting`, they wait for their QR codes and photos and
 * are then printed; where some did not load, whoever prints them is told how
 * many slips lack which, and loads those again, prints the slips as they are,
 * or leaves it (`specs/platform/staff-interface/examinations` "Slips printed
 * once they are complete").
 */
export function Slips({
  codes,
  title,
  hoursIn,
  photo,
  othersElsewhere,
  isPrinting,
  setPrinting,
}: {
  readonly codes: readonly DisclosedAccessCode[];
  readonly title: string;
  /** The hours of the candidates in `room`, or in none. */
  readonly hoursIn: (room: string | null) => Hours;
  readonly photo: SlipPhoto;
  /** What the pages say of the slips of the rooms of others, if anything. */
  readonly othersElsewhere: string | undefined;
  readonly isPrinting: boolean;
  /** Is given `false` as they are printed, or are not to be. */
  readonly setPrinting: (isPrinting: boolean) => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const list = useRef<HTMLUListElement>(null);
  const [qrCode, setQrCode] = useState<
    { readonly draw: (text: string) => string } | "failed"
  >();
  /** Whether each photo has come, by its entry, once that is known. */
  const [photos, setPhotos] = useState<ReadonlyMap<string, boolean>>(new Map());
  const loadAgain = () => {
    setQrCode((read) => (read === "failed" ? undefined : read));
    setPhotos((read) => new Map([...read].filter(([, hasCome]) => hasCome)));
  };
  // What did not load for one print is loaded again for the next.
  const [wasPrinting, setWasPrinting] = useState(false);
  if (wasPrinting !== isPrinting) {
    setWasPrinting(isPrinting);
    if (isPrinting) {
      loadAgain();
    }
  }
  useEffect(() => {
    if (qrCode !== undefined) {
      return undefined;
    }
    let isShown = true;
    qrCodes.begin().then(
      ({ qrCodeImage }) => {
        if (isShown) {
          setQrCode({ draw: qrCodeImage });
        }
      },
      () => {
        if (isShown) {
          setQrCode("failed");
        }
      },
    );
    return () => {
      isShown = false;
    };
  }, [qrCode]);

  const held =
    photo.is === "printed"
      ? codes.filter(({ has_photo: isHeld }) => isHeld === true)
      : [];
  const isRead =
    qrCode !== undefined && held.every(({ entry }) => photos.has(entry));
  const withoutPhoto = held.filter(({ entry }) => photos.get(entry) === false);
  const withoutQrCode = qrCode === "failed" ? codes : [];
  const isComplete =
    isRead && withoutPhoto.length === 0 && withoutQrCode.length === 0;
  const isAwaited = isPrinting && !isRead;
  useRead(isAwaited);
  const giveUp = useStableCallback(() => {
    setQrCode((read) => read ?? "failed");
    setPhotos(
      (read) =>
        new Map([...held.map(({ entry }) => [entry, false] as const), ...read]),
    );
  });
  useEffect(() => {
    if (!isAwaited) {
      return undefined;
    }
    // Begins anew with each that comes.
    const timer = setTimeout(giveUp, WAIT_MILLISECONDS);
    return () => clearTimeout(timer);
  }, [isAwaited, photos, qrCode, giveUp]);
  useEffect(() => {
    if (isPrinting && isComplete) {
      setPrinting(false);
      void printDrawn(list.current);
    }
  }, [isPrinting, isComplete, setPrinting]);
  const settle = useCallback((entry: string, hasCome: boolean) => {
    setPhotos((before) => new Map(before).set(entry, hasCome));
  }, []);
  return (
    <>
      {othersElsewhere === undefined ? null : (
        <p className="staff-slips-note" aria-hidden>
          {othersElsewhere}
        </p>
      )}
      <ul ref={list} className="staff-slips" aria-hidden>
        {codes.map((code) => {
          const { entry, room, has_photo: isHeld } = code;
          const { opens_at: opensAt, closes_at: closesAt } = hoursIn(room);
          return (
            <Slip
              key={entry}
              held={code}
              title={title}
              opensAt={opensAt}
              closesAt={closesAt}
              draw={qrCode === "failed" ? undefined : qrCode?.draw}
              photo={
                photo.is === "printed" &&
                isHeld === true &&
                photos.get(entry) !== false
                  ? photo.path(entry)
                  : undefined
              }
              isPhotoAwaited={isAwaited}
              note={
                photo.is === "later" && isHeld !== false
                  ? photo.note
                  : undefined
              }
              onPhoto={settle}
            />
          );
        })}
      </ul>
      {isPrinting && isRead && !isComplete ? (
        <Modal
          title={words.slipsIncomplete}
          question={
            <>
              {withoutPhoto.length === 0 ? null : (
                <p>{words.slipsWithoutPhoto(withoutPhoto.length)}</p>
              )}
              {withoutQrCode.length === 0 ? null : (
                <p>{words.slipsWithoutQrCode(withoutQrCode.length)}</p>
              )}
            </>
          }
          onCancel={() => setPrinting(false)}
        >
          <div className="provatia-dialog-actions">
            <Button variant="primary" onPress={loadAgain}>
              {strings.retry}
            </Button>
            <Button
              onPress={() => {
                setPrinting(false);
                void printDrawn(list.current);
              }}
            >
              {words.printAnyway}
            </Button>
            <Button onPress={() => setPrinting(false)}>{strings.cancel}</Button>
          </div>
        </Modal>
      ) : null}
    </>
  );
}
