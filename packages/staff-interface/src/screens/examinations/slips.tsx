/**
 * How access codes are handed over: as a link, copied, and as slips, printed
 * and cut, each with whose it is, the examination, the room, the address, the
 * code, and, where the organisation holds photos, the candidate's: of every
 * code of an examination, or of those that entering or moving a candidate has
 * just given.
 */
import type {
  DisclosedAccessCode,
  ExaminationInFull,
  Me,
} from "@provatia/platform-client";
import {
  Fragment,
  type ReactNode,
  useCallback,
  useEffect,
  useState,
} from "react";

import { copyText } from "../../clipboard.ts";
import { grouped } from "../../language/grouped.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { useStableCallback } from "../../stable-callback.ts";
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
): readonly DisclosedAccessCode[] {
  return codes.toSorted((one, other) =>
    one.reference === undefined || other.reference === undefined
      ? (one.entry_number ?? 0) - (other.entry_number ?? 0)
      : one.reference < other.reference
        ? -1
        : one.reference > other.reference
          ? 1
          : 0,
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
 * How long a print waits for the photos: an image the browser asks for has
 * no time limit of its own, so one that gets no answer would hold the print
 * for good. A photo of a few tens of kilobytes comes well within it on a
 * slow connection; one that has not is left off its slip.
 */
const PHOTOS_WAIT_MILLISECONDS = 10_000;

/** What a slip says of its candidate's photo. */
type SlipPhoto =
  /** Nothing: the organisation holds no photos. */
  | { readonly is: "none" }
  /** When the photo is printed, which is not yet, or not by this person. */
  | { readonly is: "later"; readonly note: string }
  /** The photo, read as the slips are shown, so that any print holds it. */
  | { readonly is: "printed"; readonly path: (entry: string) => string };

/** What the slips of `examination` say of the photos, printed by `me`. */
export function useSlipPhoto(
  examination: ExaminationInFull | undefined,
  me: Me,
): SlipPhoto {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  if (examination === undefined || !me.photos_held) {
    return { is: "none" };
  }
  const { id, opens_at: opens, state } = examination;
  const from = new Date(
    Date.parse(opens) - PHOTOS_BEFORE_OPENING_MILLISECONDS,
  ).toISOString();
  return me.scopes.includes("admission:write") &&
    state !== "closed" &&
    Date.now() >= Date.parse(from)
    ? {
        is: "printed",
        path: (entry) => `/v1/examinations/${id}/entries/${entry}/photo`,
      }
    : {
        is: "later",
        note: words.photoPrintedFrom(printedMoment(from, language)),
      };
}

/** The printing of slips. */
interface Printing {
  /** Whether a print waits for the photos on them. */
  readonly isAwaitingPrint: boolean;
  /** Prints them, once each photo has loaded where they hold any. */
  readonly print: (holdPhotos: boolean) => void;
  /** What {@link Slips} calls once each photo has loaded. */
  readonly onPhotosRead: () => void;
}

/** The printing of the {@link Slips} shown. */
export function usePrinting(): Printing {
  const [isAwaitingPrint, setAwaitingPrint] = useState(false);
  const onPhotosRead = useCallback(() => {
    setAwaitingPrint(false);
    window.print();
  }, []);
  return {
    isAwaitingPrint,
    print: (holdPhotos) => {
      if (holdPhotos) {
        setAwaitingPrint(true);
      } else {
        window.print();
      }
    },
    onPhotosRead,
  };
}

/** The address at which candidates enter their codes, as a person types it. */
export function entryAddress(): string {
  return new URL("/candidate/", window.location.href).href;
}

/**
 * The printed slips of `codes`, one for each candidate: whose it is, the
 * examination, the room, the address, the code, and a QR code that opens
 * the address with the code, once what draws it has loaded; and the photo
 * as `photo` says, read as the slips are shown, so that a print from the
 * browser's own menu holds it too; `onPhotosRead` is called, where
 * `isAwaitingPrint`, once each photo has loaded or is found to be none.
 */
export function Slips({
  codes,
  title,
  hoursIn,
  photo,
  isAwaitingPrint,
  othersElsewhere,
  onPhotosRead,
}: {
  readonly codes: readonly DisclosedAccessCode[];
  readonly title: string;
  /** The hours of the candidates in `room`, or in none. */
  readonly hoursIn: (room: string | null) => Hours;
  readonly photo: SlipPhoto;
  readonly isAwaitingPrint: boolean;
  /** What the pages say of the slips of the rooms of others, if anything. */
  readonly othersElsewhere: string | undefined;
  readonly onPhotosRead: () => void;
}): ReactNode {
  const [draw, setDraw] = useState<{
    readonly image: (text: string) => string;
  }>();
  useEffect(() => {
    let isShown = true;
    import("../../qr-code.ts").then(
      ({ qrCodeImage }) => {
        if (isShown) {
          setDraw({ image: qrCodeImage });
        }
      },
      () => {
        // The code and the address stand on the slip without it.
      },
    );
    return () => {
      isShown = false;
    };
  }, []);
  const areaStrings = examinationsStrings.useStrings();
  const { entryNumbered, slipRoom, slipTimes } = areaStrings.examinations;
  const language = useLanguage();
  const address = entryAddress();
  const isPhotographed = photo.is === "printed";
  const [read, setRead] = useState<ReadonlySet<string>>(new Set());
  const [missing, setMissing] = useState<ReadonlySet<string>>(new Set());
  /** Whether a print waited its time for photos that did not all come. */
  const [hasWaited, setHasWaited] = useState(false);
  useEffect(() => {
    if (
      isPhotographed &&
      isAwaitingPrint &&
      codes.every(({ entry }) => read.has(entry))
    ) {
      onPhotosRead();
    }
  }, [isPhotographed, isAwaitingPrint, codes, read, onPhotosRead]);
  useEffect(() => {
    if (!isPhotographed || !isAwaitingPrint) {
      return undefined;
    }
    const timer = setTimeout(() => {
      setHasWaited(true);
      onPhotosRead();
    }, PHOTOS_WAIT_MILLISECONDS);
    return () => clearTimeout(timer);
  }, [isPhotographed, isAwaitingPrint, onPhotosRead]);
  const settle = (entry: string, isMissing: boolean) => {
    setRead((earlier) => new Set(earlier).add(entry));
    if (isMissing) {
      setMissing((earlier) => new Set(earlier).add(entry));
    }
  };
  return (
    <>
      {othersElsewhere === undefined ? null : (
        <p className="staff-slips-note" aria-hidden>
          {othersElsewhere}
        </p>
      )}
      <ul className="staff-slips" aria-hidden>
        {codes.map((held) => {
          const {
            entry,
            reference,
            room,
            access_code: code,
            entry_url: link,
          } = held;
          const { opens_at: opens, closes_at: closes } = hoursIn(room);
          const when = printedWindow(opens, closes, language);
          return (
            <li key={entry}>
              {!isPhotographed ||
              missing.has(entry) ||
              (hasWaited && !read.has(entry)) ? null : (
                <img
                  className="staff-slip-photo"
                  src={photo.path(entry)}
                  alt={areaStrings.invigilation.photo}
                  onLoad={() => settle(entry, false)}
                  onError={() => {
                    // A record without a photo has its slip without one.
                    settle(entry, true);
                  }}
                />
              )}
              {draw === undefined ? null : (
                <img src={draw.image(link)} alt="" />
              )}
              <div>
                <strong>{holderOf(held, entryNumbered)}</strong>
                {reference === undefined ? null : <span>{reference}</span>}
                {room === null ? null : <span>{slipRoom(room)}</span>}
                <span>{title}</span>
                <span>{when.day}</span>
                <strong>{slipTimes(when.from, when.to)}</strong>
                <code>{grouped(code)}</code>
                <span>
                  {/* Nobody types the scheme, which a browser adds. */}
                  {address
                    .replace(/^https?:\/\//, "")
                    .split(/(?<=\/)/)
                    .map((part, index) => (
                      <Fragment key={index}>
                        {part}
                        <wbr />
                      </Fragment>
                    ))}
                </span>
                {photo.is === "later" ? <span>{photo.note}</span> : null}
              </div>
            </li>
          );
        })}
      </ul>
    </>
  );
}
