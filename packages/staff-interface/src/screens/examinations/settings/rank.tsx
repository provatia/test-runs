/** The rank of an examination, and who passes by it. */
import { type ReactNode, useState } from "react";

import { ReadInPlace } from "../../../api/reads.tsx";
import { errorAt } from "../../../api/refusal.tsx";
import {
  Button,
  Checkbox,
  OrderedList,
  Select,
  TextField,
  withMoved,
} from "../../../components/index.ts";
import { AddButtons } from "../../../forms/add-buttons.tsx";
import { useRemoval } from "../../../forms/form.tsx";
import { useStrings } from "../../../locales/localization.tsx";
import {
  type ExaminationsStrings,
  examinationsStrings,
} from "../../../locales/part-strings.ts";
import type { Offered } from "../offered.ts";
import { type NamedOutcome, namedOutcomes } from "../outcomes.ts";
import { line, Values } from "./fixed.tsx";
import { type FieldsProps, Fixed, useLast } from "./group.tsx";
import { type EnteredCut, NEW_CUT, type Settings } from "./settings.ts";

/** The most outcomes of a rank that the platform takes. */
const MAX_RANKED_BY = 5;

/** What the fields of a rank show, with what the test `declares`. */
type RankFieldsProps = FieldsProps & {
  readonly declared: readonly NamedOutcome[];
};

/** What the fields of a rank show, with the test `offered`. */
type OfferedRankProps = FieldsProps & { readonly offered: Offered };

/** The outcomes of the test `offered`, once it is read. */
function useDeclared({ test }: Offered): readonly NamedOutcome[] {
  const { scores: words } = useStrings();
  return test === undefined ? [] : namedOutcomes(test, words);
}

/** What the outcome `identifier` is called among those `declared`. */
function nameIn(declared: readonly NamedOutcome[], identifier: string): string {
  return (
    declared.find((each) => each.identifier === identifier)?.name ?? identifier
  );
}

/**
 * What describes that candidates see their rank, by `settings`: which
 * attempt ranks each, where they may make several (`specs/platform/ranks`
 * "Rank by the first attempt"), and that it changes until the close, where
 * they see it as they end.
 */
function rankSeen(
  { attemptLimit, reads, released, solutions }: Settings,
  { rankedByAttempt, rankSeenAtOnce }: ExaminationsStrings["examinations"],
): { readonly description?: string } {
  const isBeforeSolutions =
    reads === "score_responses_and_solutions" && solutions === "at_completion";
  const said = [
    ...(attemptLimit.trim() === "1"
      ? []
      : [rankedByAttempt[isBeforeSolutions ? "first" : "last"]]),
    ...(released === "at_completion" ? [rankSeenAtOnce] : []),
  ];
  return said.length === 0 ? {} : { description: said.join(" ") };
}

/**
 * Whether the rank states a cut, and its places, multiple, label, and the
 * outcome, one `declared` true or false, that a result within it holds true.
 */
function CutFields({
  settings,
  rules,
  refusal,
  onChange,
  declared,
}: RankFieldsProps): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const cut = settings.rankCut;
  const last = useLast(cut) ?? NEW_CUT;
  const change = (entered: Partial<EnteredCut>) => {
    if (cut !== undefined) {
      onChange({ ...settings, rankCut: { ...cut, ...entered } });
    }
  };
  const eligible = declared.filter(
    ({ cardinality, base_type: type }) =>
      cardinality === "single" && type === "boolean",
  );
  return (
    <>
      <Checkbox
        label={words.cut}
        isSelected={cut !== undefined}
        onChange={(isStated) => {
          onChange({ ...settings, rankCut: isStated ? last : undefined });
        }}
      />
      {cut === undefined ? null : (
        <>
          <TextField
            label={words.cutPlaces}
            name="cut_places"
            inputMode="numeric"
            autoComplete="off"
            isRequired
            value={cut.places}
            onChange={(places) => change({ places })}
            {...errorAt(refusal, rules, "/rank/cut/places")}
          />
          <TextField
            label={words.cutMultiple}
            description={words.cutMultipleDescription}
            name="cut_multiple"
            inputMode="decimal"
            autoComplete="off"
            isRequired
            value={cut.multiple}
            onChange={(multiple) => change({ multiple })}
            {...errorAt(refusal, rules, "/rank/cut/multiple")}
          />
          <TextField
            label={words.cutLabel}
            description={words.cutLabelDescription}
            name="cut_label"
            autoComplete="off"
            isRequired
            value={cut.label}
            onChange={(label) => change({ label })}
            {...errorAt(refusal, rules, "/rank/cut/label")}
          />
          {eligible.length === 0 && cut.eligible === "" ? null : (
            <Select<string>
              label={words.cutEligible}
              {...(cut.eligible === ""
                ? { description: words.cutOfAnyResult }
                : {})}
              value={cut.eligible}
              options={[
                { value: "", label: words.anyResult },
                ...[
                  ...new Set([
                    ...eligible.map(({ identifier }) => identifier),
                    ...(cut.eligible === "" ? [] : [cut.eligible]),
                  ]),
                ].map((identifier) => ({
                  value: identifier,
                  label: nameIn(declared, identifier),
                })),
              ]}
              onChange={(chosen) => change({ eligible: chosen })}
              {...errorAt(refusal, rules, "/rank/cut/eligible")}
            />
          )}
        </>
      )}
    </>
  );
}

/**
 * The outcomes of a rank, chosen from the numbers of one value that the test
 * `offered` declares, or why they cannot be; whether candidates see their
 * rank, where they see anything of their result; and its cut.
 */
function RankFields({
  settings,
  rules,
  refusal,
  onChange,
  offered: tested,
}: OfferedRankProps): ReactNode {
  const { isAwaited, refusal: unread, retry } = tested;
  const declared = useDeclared(tested);
  const strings = useStrings();
  const { examinations: words, rooms } = examinationsStrings.useStrings();
  const { moveUp, moveDown, movedTo } = strings.order;
  const [adding, setAdding] = useState("");
  const [announcement, setAnnouncement] = useState("");
  const [group, onRemoval] = useRemoval<HTMLFieldSetElement>();
  const chosen = settings.rankedBy;
  const nameOf = (outcome: string) => nameIn(declared, outcome);
  const change = (rankedBy: readonly string[]) => {
    onChange({ ...settings, rankedBy });
  };
  const rankable = declared.filter(
    ({ cardinality, base_type: type, isRepeated }) =>
      cardinality === "single" &&
      (type === "integer" || type === "float") &&
      !isRepeated,
  );
  const offered = rankable.filter(
    ({ identifier }) => !chosen.includes(identifier),
  );
  const full =
    chosen.length >= MAX_RANKED_BY
      ? rules["/rank/outcomes"]
      : offered.length === 0
        ? words.rankHasAll
        : undefined;
  /** The score chosen and not added, which the rank would not have. */
  const awaited = offered.some(({ identifier }) => identifier === adding)
    ? adding
    : "";
  const list = errorAt(refusal, rules, "/rank/outcomes");
  return (
    <fieldset ref={group} className="staff-group">
      <legend>{words.rank}</legend>
      <p>
        {chosen.length > 0
          ? words.rankInOrder
          : settings.test === ""
            ? words.needsTest
            : words.noRank}
      </p>
      {list.errorMessage === undefined ? null : (
        <p
          className="provatia-field-error"
          role="alert"
          data-refused=""
          tabIndex={-1}
        >
          {list.errorMessage}
        </p>
      )}
      {chosen.length === 0 ? null : (
        <OrderedList<string>
          label={words.rank}
          items={chosen}
          itemKey={(outcome) => outcome}
          itemName={nameOf}
          moveUpLabel={moveUp}
          moveDownLabel={moveDown}
          movedText={movedTo}
          announcement={announcement}
          onMove={(from, to) => change(withMoved(chosen, from, to))}
        >
          {(outcome, index) => {
            const fault = errorAt(
              refusal,
              rules,
              `/rank/outcomes/${String(index)}`,
            ).errorMessage;
            return (
              <>
                <div>
                  <p>{nameOf(outcome)}</p>
                  {fault === undefined ? null : (
                    <p
                      className="provatia-field-error"
                      role="alert"
                      data-refused=""
                      tabIndex={-1}
                    >
                      {fault}
                    </p>
                  )}
                </div>
                <Button
                  label={words.removeRankOutcome(nameOf(outcome))}
                  variant="text"
                  onPress={() => {
                    onRemoval(() => {
                      change(chosen.filter((_, place) => place !== index));
                      setAnnouncement(
                        words.rankOutcomeRemoved(nameOf(outcome)),
                      );
                    });
                  }}
                >
                  {rooms.remove}
                </Button>
              </>
            );
          }}
        </OrderedList>
      )}
      {unread === undefined && !isAwaited ? null : (
        <ReadInPlace isAwaited={isAwaited} refusal={unread} onRetry={retry} />
      )}
      {rankable.length === 0 ? null : (
        <div className="staff-inline-form">
          {full === undefined ? (
            <Select<string>
              label={words.rankOutcome}
              value={awaited}
              options={[
                { value: "", label: words.chooseOutcome },
                ...offered.map(({ identifier }) => ({
                  value: identifier,
                  label: nameOf(identifier),
                })),
              ]}
              onChange={setAdding}
            />
          ) : null}
          <AddButtons
            full={full}
            awaited={
              awaited === "" ? undefined : words.rankAwaits(nameOf(awaited))
            }
            variant="secondary"
            buttons={[
              {
                label: words.addToRank,
                onPress: () => {
                  if (awaited !== "") {
                    change([...chosen, awaited]);
                    setAdding("");
                  }
                },
              },
            ]}
          />
        </div>
      )}
      {chosen.length === 0 || settings.reads === "nothing" ? null : (
        <Checkbox
          label={words.rankShown}
          {...rankSeen(settings, words)}
          isSelected={settings.rankShown}
          onChange={(rankShown) => onChange({ ...settings, rankShown })}
          {...errorAt(refusal, rules, "/rank/shown_to_candidates")}
        />
      )}
      {chosen.length === 0 ? null : (
        <CutFields
          settings={settings}
          rules={rules}
          refusal={refusal}
          onChange={onChange}
          declared={declared}
        />
      )}
    </fieldset>
  );
}

/**
 * The outcomes the entries are ranked by, in order, whether candidates see
 * their rank, and its cut; `fixedBy` gives why they no longer change.
 */
export function RankField({
  fixedBy,
  ...fields
}: OfferedRankProps & { readonly fixedBy: string | undefined }): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const declared = useDeclared(fields.offered);
  const { rankedBy, rankShown, rankCut: cut, reads } = fields.settings;
  return fixedBy === undefined ? (
    <RankFields {...fields} />
  ) : (
    <Fixed label={words.rank} reason={fixedBy}>
      {rankedBy.length === 0 ? (
        <p>{words.notRanked}</p>
      ) : (
        <>
          <p>{words.rankInOrder}</p>
          <ol>
            {rankedBy.map((outcome) => (
              <li key={outcome}>{nameIn(declared, outcome)}</li>
            ))}
          </ol>
          <Values
            label={words.rank}
            said={[
              reads !== "nothing" &&
                (rankShown ? words.rankShown : words.rankNotShown),
              ...(cut === undefined
                ? [words.noCut]
                : [
                    line(words.cutPlaces, cut.places),
                    line(words.cutMultiple, cut.multiple),
                    line(words.cutLabel, cut.label),
                    cut.eligible !== "" &&
                      line(words.cutEligible, nameIn(declared, cut.eligible)),
                  ]),
            ]}
          />
        </>
      )}
    </Fixed>
  );
}
