/**
 * What candidates just entered in an examination are given: their access
 * codes, which the answer to the request alone discloses beside the page of
 * all codes, or where a code is found that the answer does not hold.
 */
import type {
  DisclosedAccessCode,
  Entry,
  ExaminationInFull,
  Me,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Button, Row, Rows } from "../../components/index.ts";
import { grouped } from "../../language/grouped.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { ActionLink } from "../../navigation/routing.tsx";
import { hoursOf } from "./rooms/rooms.ts";
import {
  entryAddress,
  handedOut,
  holderOf,
  Slips,
  useCopyLink,
  usePrinting,
  useSlipPhoto,
} from "./slips.tsx";

/** What an entry says of its candidate. */
type Named = Pick<Entry, "candidate_record" | "name" | "reference">;

/**
 * The access code that `added`, the entry of the candidate `known` names,
 * was given, none where the answer that added it does not hold one.
 */
function codeOf(
  added: Entry,
  known: Named | undefined,
): readonly DisclosedAccessCode[] {
  const { id, access_code: code } = added;
  return code === undefined
    ? []
    : [
        {
          ...known,
          ...added,
          entry: id,
          access_code: code,
          entry_url: `${entryAddress()}#${code}`,
        },
      ];
}

/** The codes of the entries `added` to `examination`. */
export function NewCodes({
  examination,
  added,
  known,
  alreadyThere = 0,
  me,
  children,
}: {
  readonly examination: ExaminationInFull;
  readonly added: readonly Entry[];
  /** The entries they come from, which name the candidates. */
  readonly known: readonly Named[];
  /** How many others had an entry in the examination before. */
  readonly alreadyThere?: number;
  readonly me: Me;
  /** What is to be known beside the codes. */
  readonly children?: ReactNode;
}): ReactNode {
  const strings = useStrings();
  const areaStrings = examinationsStrings.useStrings();
  const words = areaStrings.examinations;
  const language = useLanguage();
  const copyLink = useCopyLink();
  const photo = useSlipPhoto(examination, me);
  const { isAwaitingPrint, print, onPhotosRead } = usePrinting();
  const { id, title, state } = examination;
  const byRecord = new Map(known.map((each) => [each.candidate_record, each]));
  const codes = handedOut(
    added.flatMap((entry) =>
      codeOf(entry, byRecord.get(entry.candidate_record)),
    ),
  );
  const [first] = codes;
  const without = added
    .filter((entry) => entry.access_code === undefined)
    .map(
      (entry) =>
        byRecord.get(entry.candidate_record)?.name ??
        words.entryNumbered(entry.entry_number ?? 0),
    );
  const said = [
    ...(without.length === 0
      ? []
      : [
          state === "draft"
            ? words.codesOncePublished
            : first === undefined
              ? words.codesWithOthers
              : words.codeWithOthers(
                  new Intl.ListFormat(language).format(without),
                ),
        ]),
    ...(alreadyThere === 0 ? [] : [words.alreadyThere(alreadyThere)]),
  ];
  const elsewhere =
    said.length === 0 ? null : (
      <section className="staff-step">
        <p>{said.join(" ")}</p>
        <ActionLink
          to={`/examinations/${id}`}
          variant={first === undefined ? "primary" : "secondary"}
        >
          {words.openExamination(title)}
        </ActionLink>
      </section>
    );
  const printButton = (variant: "primary" | "secondary") => (
    <Button variant={variant} onPress={() => print(photo.is === "printed")}>
      {words.printSlips(codes.length)}
    </Button>
  );
  return (
    <>
      {/* Below hundreds of codes nobody would read it. */}
      {codes.length > 1 ? elsewhere : null}
      {first === undefined ? null : codes.length === 1 ? (
        <section className="staff-step">
          <h2>{words.newCode}</h2>
          <p className="staff-new-code">
            <code>{grouped(first.access_code)}</code>
          </p>
          {children}
          <div className="staff-actions">
            <Button variant="primary" onPress={() => copyLink(first)}>
              {strings.handover.copyLink}
            </Button>
            {printButton("secondary")}
          </div>
        </section>
      ) : (
        <section className="staff-section staff-new-codes">
          {children}
          <div className="staff-actions">{printButton("primary")}</div>
          <Rows
            label={words.newCodes}
            rows={codes}
            rowKey={({ entry }) => entry}
          >
            {(code) => (
              <Row
                title={holderOf(code, words.entryNumbered)}
                value={<code>{grouped(code.access_code)}</code>}
                actions={
                  <Button
                    variant="text"
                    label={words.copyLinkOf(
                      holderOf(code, words.entryNumbered),
                    )}
                    onPress={() => copyLink(code)}
                  >
                    {strings.handover.copyLink}
                  </Button>
                }
              />
            )}
          </Rows>
        </section>
      )}
      {codes.length > 1 ? null : elsewhere}
      {first === undefined ? null : (
        <Slips
          codes={codes}
          title={title}
          hoursIn={(room) => hoursOf(examination, room)}
          photo={photo}
          isAwaitingPrint={isAwaitingPrint}
          othersElsewhere={undefined}
          onPhotosRead={onPhotosRead}
        />
      )}
    </>
  );
}
