/**
 * What the page of a draft and the confirmation of its publication say of its
 * test: whether it has a later version, which other examinations can show
 * questions of it, and which of these were annulled or corrected there
 * (`specs/platform/staff-interface/examinations` "Shared items before the
 * publication", "Corrected questions before the publication").
 */
import type {
  CorrectedItem,
  ExaminationInFull,
} from "@provatia/platform-client";
import type { ReactNode } from "react";

import type { Operation, Read } from "../../api/operation.ts";
import { Button, Notice } from "../../components/index.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { examinationsStrings } from "../../locales/part-strings.ts";
import { useNavigate } from "../../navigation/routing.tsx";
import { shownTime } from "../../time/shown.ts";
import { type Corrected, giveVersion, storeCorrected } from "./next-version.ts";

/** How many examinations the platform names, where more share questions. */
const NAMED = 20;

/**
 * The later versions of questions of `examination`, a draft, that are in force
 * in another since they were corrected.
 */
export function correctedOf({
  shared_items: shared = [],
}: ExaminationInFull): Corrected {
  const corrected = new Map<string, number>();
  for (const { item, version } of shared.flatMap(
    ({ corrected_items: items = [] }) => items,
  )) {
    corrected.set(item, Math.max(version, corrected.get(item) ?? 0));
  }
  return corrected;
}

/** The later version of its test that a draft does not offer, if there is one. */
function laterVersion({
  test_version: offered,
  latest_test_version: latest = offered,
}: ExaminationInFull): number | undefined {
  return latest > offered ? latest : undefined;
}

/** Whether there is something to say of the test of the draft `examination`. */
export function hasSaid(examination: ExaminationInFull): boolean {
  return (
    laterVersion(examination) !== undefined ||
    (examination.shared_items ?? []).length > 0
  );
}

/** The first `titles` of `count` questions, after what they are. */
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
      {/* The questions may be of any language. */}
      <span lang="">{titles.join("; ")}</span>
      {titles.length < count ? "; …" : null}
    </>
  );
}

/** The questions `items`, corrected in the examination of their row. */
function CorrectedThere({
  items,
}: {
  readonly items: readonly CorrectedItem[];
}): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const titles = items.flatMap(({ title }) => title ?? []);
  return items.length === 0 ? null : (
    <>
      {". "}
      {words.correctedThere(items.length)}
      {titles.length === 0 ? null : (
        <Titles titles={titles} count={items.length} />
      )}
    </>
  );
}

type Shared = NonNullable<ExaminationInFull["shared_items"]>;

/**
 * The examinations that share questions with a draft, each with these, and then
 * what a question corrected there means for the draft, and, to one who `changes`
 * it, what to do about one annulled there.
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
  const isCorrected = shared.some(
    ({ corrected_items: items = [] }) => items.length > 0,
  );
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
            <CorrectedThere items={other.corrected_items ?? []} />
          </li>
        ))}
      </ul>
      {shared.length < NAMED ? null : <p>{words.sharedLatest(NAMED)}</p>}
      {isFaulty && changes ? <p>{words.annulledConsequences}</p> : null}
      {isCorrected ? <p>{words.correctedConsequences}</p> : null}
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
  return (
    <>
      {later === undefined ? null : (
        <p>{words.earlierVersion(offered, later)}</p>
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
 * there is, or else the next, which holds the questions corrected in another
 * examination, and which one who `corrects` tests has stored.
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
  if (examination.shared_items === undefined) {
    return changes ? <Notice>{words.sharedUnchecked}</Notice> : null;
  }
  const later = laterVersion(examination);
  const corrected = correctedOf(examination);
  const give = async (version: number, said = words.hasVersion(version)) => {
    const given = await giveVersion(giving, examination, read, version);
    if (given !== undefined) {
      onGiven(said);
    }
  };
  const correct = async () => {
    const stored = await storeCorrected(giving, examination, corrected);
    if (stored === "changed") {
      await read.renew();
    } else if (stored === "in_sets") {
      // Its page leads to the set, and then to the test.
      const [question = ""] = corrected.keys();
      navigate(`/item-bank/${question}`);
    } else if (stored !== undefined) {
      const { version, isAssembled } = stored;
      await give(version, isAssembled ? words.hasLatest(version) : undefined);
    }
  };
  // Adding candidates is the one filled button of a draft that has none.
  const variant =
    corrected.size > 0 && examination.entries > 0 ? "primary" : "secondary";
  return hasSaid(examination) ? (
    <Notice>
      <SaidOfTest examination={examination} changes={changes} />
      {!changes ? null : later !== undefined ? (
        <Button variant={variant} onPress={() => give(later)}>
          {words.useTestVersion(later)}
        </Button>
      ) : corrected.size === 0 ? null : corrects ? (
        <Button variant={variant} onPress={correct}>
          {words.useCorrected(corrected.size)}
        </Button>
      ) : (
        <p>{words.authorCorrects}</p>
      )}
    </Notice>
  ) : null;
}
