/**
 * The access codes of an examination, each with the candidate it is for: to
 * be handed out as slips that are printed and cut, with the candidate's room
 * and, where the organisation holds photos, their photo, read out, sent as a
 * link, or saved as a file, and each replaced when another candidate has
 * seen it. The audit trail records that they, and each photo, were shown.
 */
import type {
  DisclosedAccessCode,
  ExaminationInFull,
  Me,
  ReplacedAccessCode,
} from "@provatia/platform-client";
import {
  Fragment,
  type ReactNode,
  useCallback,
  useEffect,
  useState,
} from "react";

import { useEvery, useLoaded, usePagedRows } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import {
  Button,
  copyText,
  Row,
  useStableCallback,
} from "../../components/index.ts";
import { ConfirmedButton } from "../../forms/confirmed-button.tsx";
import { FileButton } from "../../forms/file-button.tsx";
import { grouped } from "../../language/grouped.ts";
import { printedMoment, printedWindow } from "../../language/time.ts";
import { Listing } from "../../lists/listing.tsx";
import { SearchField } from "../../lists/search-field.tsx";
import { examinationsStrings } from "../../locales/examinations/strings.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { DAY_MILLISECONDS } from "../../time-units.ts";
import { useToast } from "../../toast.tsx";
import { useFiltered } from "./filtered.ts";

/** What a code is found by. */
function textOf({
  name,
  reference,
  entry_number: number,
}: DisclosedAccessCode): string {
  return [name, reference, number]
    .filter((part) => part !== undefined)
    .join(" ");
}

/**
 * Whom `code` is for: the candidate's name, or, where the platform gives
 * none, as to a credential that reads no candidate record, the entry's
 * number, by `numbered`.
 */
function holderOf(
  code: DisclosedAccessCode,
  numbered: (number: number) => string,
): string {
  return code.name ?? numbered(code.entry_number ?? 0);
}

/**
 * `codes` in the order a room hands them out: by the candidates'
 * references where they are named, and by entry number otherwise.
 */
function handedOut(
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

/** The address at which candidates enter their codes, as a person types it. */
function entryAddress(): string {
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
function Slips({
  codes,
  title,
  when,
  photo,
  isAwaitingPrint,
  othersElsewhere,
  onPhotosRead,
}: {
  readonly codes: readonly DisclosedAccessCode[];
  readonly title: string;
  /** When it is held, in the lines of a slip. */
  readonly when: readonly string[];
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
  const { entryNumbered, slipRoom } = areaStrings.examinations;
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
    return () => {
      clearTimeout(timer);
    };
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
          return (
            <li key={entry}>
              {!isPhotographed ||
              missing.has(entry) ||
              (hasWaited && !read.has(entry)) ? null : (
                <img
                  className="staff-slip-photo"
                  src={photo.path(entry)}
                  alt={areaStrings.invigilation.photo}
                  onLoad={() => {
                    settle(entry, false);
                  }}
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
                {when.map((line) => (
                  <span key={line}>{line}</span>
                ))}
                <code>{grouped(code, " ")}</code>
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

/** The codes `codes` of `examination`. */
function Codes({
  examination,
  codes,
  onChanged,
}: {
  readonly examination: ExaminationInFull;
  readonly codes: readonly DisclosedAccessCode[];
  readonly onChanged: () => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const say = useToast();
  const replacing = useOperation({ isOfRows: true });
  const { id, state } = examination;
  const isOpen = state === "published";
  const { found, sought, onSearch } = useFiltered(codes, textOf);
  const pages = usePagedRows(sought, found, {
    refusal: undefined,
    reload: onChanged,
  });
  const holder = useCallback(
    (code: DisclosedAccessCode) => holderOf(code, words.entryNumbered),
    [words],
  );
  const replace = useStableCallback((code: DisclosedAccessCode) => {
    const send = async () => {
      const answer = await replacing.send<ReplacedAccessCode>(
        "POST",
        `/v1/examinations/${id}/entries/${code.entry}/access-code`,
      );
      if (answer !== undefined) {
        say(words.codeReplaced(holder(code)));
        onChanged();
      }
    };
    // The operation shows a refusal, and never rejects.
    void send();
  });
  const copyLink = useStableCallback((code: DisclosedAccessCode) => {
    const copy = async () => {
      const isCopied = await copyText(code.entry_url);
      say(isCopied ? words.linkCopied(holder(code)) : words.linkNotCopied);
    };
    void copy();
  });
  const row = useCallback(
    (code: DisclosedAccessCode) => (
      <Row
        title={holder(code)}
        value={<code>{grouped(code.access_code, " ")}</code>}
        actions={
          <>
            <Button
              variant="text"
              label={words.copyLinkOf(holder(code))}
              onPress={() => {
                copyLink(code);
              }}
            >
              {strings.handover.copyLink}
            </Button>
            {isOpen ? (
              <ConfirmedButton
                label={words.replaceCode}
                name={words.replaceCodeOf(holder(code))}
                variant="text"
                confirmation={{
                  title: words.replaceCodeTitle(holder(code)),
                  consequences: words.replaceCodeConsequences,
                }}
                onConfirm={() => {
                  replace(code);
                }}
              />
            ) : null}
          </>
        }
      >
        {code.reference}
      </Row>
    ),
    [strings, words, isOpen, copyLink, replace, holder],
  );
  return (
    <>
      <RefusalNotice refusal={replacing.refusal} isOfRows />
      {codes.length < 10 ? null : (
        <SearchField label={strings.findPerson} onSearch={onSearch} />
      )}
      <Listing
        label={words.accessCodes}
        pages={pages}
        rowKey={({ entry }) => entry}
        emptyText={codes.length === 0 ? strings.nobody : strings.nobodyFound}
      >
        {row}
      </Listing>
    </>
  );
}

/**
 * The screen of the access codes of the examination `id`, for `me`, whose
 * slips hold the photos of the candidates where they may be printed.
 */
export function AccessCodeScreen({
  id,
  me,
}: {
  readonly id: string;
  readonly me: Me;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  const path = `/v1/examinations/${id}`;
  const examination = useLoaded<ExaminationInFull>(path);
  const disclosed = useEvery<DisclosedAccessCode>(`${path}/access-codes`);
  const [isAwaitingPrint, setAwaitingPrint] = useState(false);
  const photosRead = useCallback(() => {
    setAwaitingPrint(false);
    window.print();
  }, []);
  const parent = {
    to: `/examinations/${id}`,
    title: examination.value?.title ?? strings.areas.examinations,
  };
  if (
    examination.value === undefined ||
    !disclosed.isRead ||
    disclosed.refusal !== undefined
  ) {
    return (
      <UnreadPage
        title={words.accessCodes}
        parent={parent}
        refusal={examination.refusal ?? disclosed.refusal}
      />
    );
  }
  const { title, opens_at: opens, closes_at: closes } = examination.value;
  const codes = handedOut(disclosed.entries);
  const photosFrom = new Date(
    Date.parse(opens) - PHOTOS_BEFORE_OPENING_MILLISECONDS,
  ).toISOString();
  const photo: SlipPhoto = !me.photos_held
    ? { is: "none" }
    : me.scopes.includes("admission:write") &&
        examination.value.state !== "closed" &&
        Date.now() >= Date.parse(photosFrom)
      ? {
          is: "printed",
          path: (entry) => `${path}/entries/${entry}/photo`,
        }
      : {
          is: "later",
          note: words.photoPrintedFrom(printedMoment(photosFrom, language)),
        };
  // A staff member bound to rooms of the examination prints theirs alone.
  const ofExamination = me.assignments.filter(
    (assignment) => assignment.examination === id,
  );
  const isBound =
    !me.roles.includes("administrator") &&
    examination.value.rooms.length > 0 &&
    ofExamination.length > 0 &&
    ofExamination.every(({ room }) => room !== null);
  return (
    <>
      <Page
        title={words.accessCodes}
        parent={parent}
        lead={<p>{words.accessCodesPurpose(entryAddress())}</p>}
        actions={
          <>
            <FileButton
              label={words.saveAccessCodes}
              path={`${path}/access-codes?format=csv`}
              name={`${words.accessCodesFile}.csv`}
            />
            <Button
              variant="primary"
              onPress={() => {
                // Printed once each photo has loaded.
                if (photo.is === "printed" && codes.length > 0) {
                  setAwaitingPrint(true);
                } else {
                  window.print();
                }
              }}
            >
              {words.print}
            </Button>
          </>
        }
      >
        <Codes
          examination={examination.value}
          codes={codes}
          onChanged={disclosed.reload}
        />
      </Page>
      <Slips
        codes={codes}
        title={title}
        when={printedWindow(opens, closes, language)}
        photo={photo}
        isAwaitingPrint={isAwaitingPrint}
        othersElsewhere={isBound ? words.otherRoomsPrinted : undefined}
        onPhotosRead={photosRead}
      />
    </>
  );
}
