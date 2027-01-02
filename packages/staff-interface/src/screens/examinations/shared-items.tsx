/**
 * What the page of a draft and the confirmation of its publication say of its
 * test: whether it, or anything that it holds, has a later version, and which
 * of these is an earlier one again, which
 * other examinations can show questions of it, and which of these were annulled
 * there (`specs/platform/staff-interface/examinations` "Corrected content
 * before the publication", "Shared items before the publication").
 */
import type {
  ExaminationInFull,
  SupersededContent,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import type { Operation, Read } from "../../api/operation.ts";
import { Button, Notice } from "../../components/index.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { useNavigate } from "../../navigation/routing.tsx";
import { shownTime } from "../../time/shown.ts";
import { giveVersion, storeCorrected } from "./next-version.ts";

/** How many examinations the platform names, where more share questions. */
const NAMED = 20;

/** How many titles are named of the corrected content of a kind. */
const TITLES = 10;

/** The later version of its test that a draft does not offer, if there is one. */
function laterVersion({
  test_version: offered,
  latest_test_version: latest = offered,
}: ExaminationInFull): number | undefined {
  return latest > offered ? latest : undefined;
}

/** What a draft holds in an earlier version than there is. */
interface Superseded {
  readonly corrected: readonly SupersededContent[];
  /** That of which the latest version is an earlier one again. */
  readonly putBack: readonly SupersededContent[];
}

/** What the draft holds in an earlier version than there is. */
function supersededIn({
  superseded_content: all = [],
}: ExaminationInFull): Superseded {
  const isPutBack = ({ restored_version: restored }: SupersededContent) =>
    restored !== undefined;
  return {
    corrected: all.filter((content) => !isPutBack(content)),
    putBack: all.filter(isPutBack),
  };
}

/** Whether the draft `examination` holds something that was corrected since. */
export function isUncorrected(examination: ExaminationInFull): boolean {
  return supersededIn(examination).corrected.length > 0;
}

/** Whether there is something to say of the test of the draft `examination`. */
export function hasSaid(examination: ExaminationInFull): boolean {
  return (
    laterVersion(examination) !== undefined ||
    (examination.superseded_content ?? []).length > 0 ||
    (examination.shared_items ?? []).length > 0
  );
}

/** The first `titles` of `count` questions or the like, after what they are. */
function Titles({
  titles,
  count,
}: {
  readonly titles: readonly string[];
  readonly count: number;
}): ReactNode {
  return (
    <>
      {": "}
      {/* The titles may be of any language. */}
      <span lang="">{titles.join("; ")}</span>
      {titles.length < count ? "; …" : null}
    </>
  );
}

/** Names `corrected`, what the test of a draft holds and was corrected since. */
function Corrected({ corrected }: Pick<Superseded, "corrected">): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const kinds = (["item", "stimulus", "section"] as const).map((kind) => ({
    kind,
    held: corrected.filter((content) => content.kind === kind),
  }));
  return (
    <div className="staff-said-of-list">
      <p>{words.correctedSince}:</p>
      <ul className="staff-list" aria-label={words.correctedSince}>
        {kinds.map(({ kind, held }) => {
          const titles = held.flatMap(({ title }) => title ?? []);
          return held.length === 0 ? null : (
            <li key={kind}>
              {words.correctedCount[kind](held.length)}
              {titles.length === 0 ? null : (
                <Titles titles={titles.slice(0, TITLES)} count={held.length} />
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}

/**
 * Names each of `putBack`, with the version that it is again, and says whether
 * `later`, the later version of the test, has it, if there is one.
 */
function PutBack({
  putBack,
  later,
}: Pick<Superseded, "putBack"> & {
  readonly later: number | undefined;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  return (
    <div className="staff-said-of-list">
      <p>{words.putBackSince}:</p>
      <ul className="staff-list" aria-label={words.putBackSince}>
        {putBack.slice(0, TITLES).map((content) => (
          <li key={content.id}>
            {content.title === undefined && content.kind !== "test" ? (
              words.correctedCount[content.kind](1)
            ) : (
              <span lang="">{content.title}</span>
            )}
            {": "}
            {words.isVersionAgain(
              content.latest_version,
              content.restored_version ?? 1,
            )}
            {later === undefined || content.in_latest_test !== true
              ? null
              : `, ${words.isInTest(later)}`}
          </li>
        ))}
        {putBack.length > TITLES ? <li>…</li> : null}
      </ul>
      {later === undefined &&
      putBack.some(({ kind }) => kind === "stimulus") ? (
        <p>{words.passagesComeAlong}</p>
      ) : null}
    </div>
  );
}

type Shared = NonNullable<ExaminationInFull["shared_items"]>;

/**
 * The examinations that share questions with a draft, each with these, and then,
 * to one who `changes` it, what to do about one annulled there.
 */
function SharedItems({
  shared,
  changes,
}: {
  readonly shared: Shared;
  readonly changes: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const language = useLanguage();
  // A test given every year has the same title every time.
  const dated = ({ title, opens_at: opens }: Shared[number]) =>
    `${title} (${shownTime(opens, language)})`;
  const isFaulty = shared.some(({ annulled = 0 }) => annulled > 0);
  return (
    <div className="staff-said-of-list">
      <p>{words.sharedConsequences}</p>
      <ul className="staff-list" aria-label={words.sharedItems}>
        {shared.map((other) => (
          <li key={other.examination}>
            {other.same_test
              ? words.sameTestAs(dated(other))
              : words.sharedWith(dated(other), other.items)}
            {other.same_test || other.titles === undefined ? null : (
              <Titles titles={other.titles} count={other.items} />
            )}
            {(other.annulled ?? 0) === 0 ? null : (
              <>
                {". "}
                {words.annulledThere(other.annulled ?? 0)}
                {other.annulled_titles === undefined ? null : (
                  <Titles
                    titles={other.annulled_titles}
                    count={other.annulled_titles.length}
                  />
                )}
              </>
            )}
          </li>
        ))}
      </ul>
      {shared.length < NAMED ? null : <p>{words.sharedLatest(NAMED)}</p>}
      {isFaulty && changes ? <p>{words.annulledConsequences}</p> : null}
    </div>
  );
}

/**
 * What is said of the test of the draft `examination`, where there is, to one
 * who `changes` the draft or not.
 */
export function SaidOfTest({
  examination,
  changes,
}: {
  readonly examination: ExaminationInFull;
  readonly changes: boolean;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { shared_items: shared = [], test_version: offered } = examination;
  const later = laterVersion(examination);
  const { corrected, putBack } = supersededIn(examination);
  return (
    <>
      {later === undefined ? null : (
        <p>{words.earlierVersion(offered, later)}</p>
      )}
      {corrected.length === 0 ? null : <Corrected corrected={corrected} />}
      {putBack.length === 0 ? null : (
        <PutBack putBack={putBack} later={later} />
      )}
      {shared.length === 0 ? null : (
        <SharedItems shared={shared} changes={changes} />
      )}
    </>
  );
}

/**
 * What the page of the draft `examination`, read as `read`, says of its test;
 * and, for one who `changes` the draft, that it could not be checked when the
 * platform did not answer with it, and the way to a later version: the latest
 * there is, or else the next, which holds what was corrected since, or what
 * was put back, and which one who `corrects` tests has stored.
 */
export function TestNotice({
  examination,
  read,
  giving,
  changes,
  corrects,
  onGiven,
}: {
  readonly examination: ExaminationInFull;
  readonly read: Read;
  /** Gives it the version, and is held by the page, which this may leave. */
  readonly giving: Operation;
  readonly changes: boolean;
  readonly corrects: boolean;
  /** Is told, once the draft offers another version, what to say of it. */
  readonly onGiven: (said: string) => void;
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const navigate = useNavigate();
  const [kept, setKept] = useState<readonly SupersededContent[]>([]);
  const [uncompared, setUncompared] = useState<readonly string[]>([]);
  if (examination.shared_items === undefined) {
    return changes ? <Notice>{words.sharedUnchecked}</Notice> : null;
  }
  const later = laterVersion(examination);
  const { corrected, putBack } = supersededIn(examination);
  const give = async (version: number, said = words.hasVersion(version)) => {
    const given = await giveVersion(giving, examination, read, version);
    if (given !== undefined) {
      onGiven(said);
    }
  };
  const correct = async (
    taken: readonly SupersededContent[],
    left: readonly SupersededContent[],
  ) => {
    const stored = await storeCorrected(giving, examination, taken, left);
    if (stored === "changed") {
      await read.renew();
    } else if (stored === "in_sets") {
      // Its page leads to the set, and then to the test.
      navigate(`/item-bank/${taken[0]?.id ?? ""}`);
    } else if (stored !== undefined) {
      const { version, isAssembled } = stored;
      setKept(stored.kept);
      setUncompared(stored.uncompared);
      if (version !== undefined) {
        await give(version, isAssembled ? words.hasLatest(version) : undefined);
      }
    }
  };
  // Adding candidates is the one filled button of a draft that has none.
  const variant =
    corrected.length > 0 &&
    examination.entries > 0 &&
    !putBack.some(({ in_latest_test: isHeld }) => isHeld)
      ? "primary"
      : "secondary";
  return hasSaid(examination) || uncompared.length > 0 ? (
    <Notice>
      <SaidOfTest examination={examination} changes={changes} />
      {uncompared.length === 0 ? null : (
        <p>
          {words.pointsNotCompared}
          <Titles titles={uncompared} count={uncompared.length} />
          {". "}
          {words.comparePoints}
        </p>
      )}
      {kept.length === 0 ? null : (
        <p>
          {words.givesOtherPoints}
          <Titles
            titles={kept.flatMap(({ title }) => title ?? [])}
            count={kept.length}
          />
          {". "}
          {words.givePointsBefore}
        </p>
      )}
      {!changes ? null : later !== undefined ? (
        <Button variant={variant} onPress={() => give(later)}>
          {words.useTestVersion(later)}
        </Button>
      ) : corrected.length + putBack.length === 0 ? null : corrects ? (
        <>
          {corrected.length === 0 ? null : (
            <Button
              variant={variant}
              onPress={() => correct(corrected, putBack)}
            >
              {words.useCorrected}
            </Button>
          )}
          {putBack.length === 0 ? null : (
            <Button onPress={() => correct(putBack, corrected)}>
              {words.usePutBack(putBack.length)}
            </Button>
          )}
        </>
      ) : corrected.length === 0 ? null : (
        <p>{words.authorCorrects}</p>
      )}
    </Notice>
  ) : null;
}
