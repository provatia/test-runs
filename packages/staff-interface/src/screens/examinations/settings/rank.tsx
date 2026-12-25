/** The rank of an examination, and who passes by it. */
import type { DeclaredOutcome } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { ReadInPlace } from "../../../api/reads.tsx";
import { errorAt } from "../../../api/refusal.tsx";
import {
  Button,
  Checkbox,
  OrderedList,
  Select,
  TextField,
} from "../../../components/index.ts";
import { AddButtons } from "../../../forms/add-buttons.tsx";
import { useRemoval } from "../../../forms/form.tsx";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useStrings } from "../../../locales/localization.tsx";
import type { Offered } from "../offered.ts";
import { type FieldsProps, Fixed } from "./group.tsx";
import { type EnteredCut, NEW_CUT } from "./settings.ts";

/** The most outcomes of a rank that the platform takes. */
const MAX_RANKED_BY = 5;

/** What the fields of a rank show, with what the test `declares`. */
type RankFieldsProps = FieldsProps & {
  readonly declared: readonly DeclaredOutcome[];
};

/** What the fields of a rank show, with the test `offered`. */
type OfferedRankProps = FieldsProps & { readonly offered: Offered };

/**
 * What the outcome `identifier` is called among those `declared`: by the
 * label candidates read, with the identifier where two have the same.
 */
export function outcomeName(
  identifier: string,
  declared: readonly DeclaredOutcome[],
): string {
  const label = declared.find((each) => each.identifier === identifier)?.label;
  return label === undefined
    ? identifier
    : declared.filter((each) => each.label === label).length > 1
      ? `${label} (${identifier})`
      : label;
}

/**
 * Whether the rank states a cut, and its places, multiple, label, and the
 * outcome of the test `declares`, true or false, that a result within it
 * holds true.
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
          onChange({ ...settings, rankCut: isStated ? NEW_CUT : undefined });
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
            onChange={(places) => {
              change({ places });
            }}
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
            onChange={(multiple) => {
              change({ multiple });
            }}
            {...errorAt(refusal, rules, "/rank/cut/multiple")}
          />
          <TextField
            label={words.cutLabel}
            description={words.cutLabelDescription}
            name="cut_label"
            autoComplete="off"
            isRequired
            value={cut.label}
            onChange={(label) => {
              change({ label });
            }}
            {...errorAt(refusal, rules, "/rank/cut/label")}
          />
          {eligible.length === 0 && cut.eligible === "" ? null : (
            <Select<string>
              label={words.cutEligible}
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
                  label: outcomeName(identifier, declared),
                })),
              ]}
              onChange={(chosen) => {
                change({ eligible: chosen });
              }}
              {...errorAt(refusal, rules, "/rank/cut/eligible")}
            />
          )}
        </>
      )}
    </>
  );
}

/**
 * The outcomes of a rank, chosen from the numbers of one value the test
 * `offered` declares, or why they cannot be, whether candidates see their rank, where they see anything of
 * their result, and its cut.
 */
function RankFields({
  settings,
  rules,
  refusal,
  onChange,
  offered: { test, isAwaited, refusal: unread, retry },
}: OfferedRankProps): ReactNode {
  const declared = test?.outcomes ?? [];
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { moveUp, moveDown, movedTo } = strings.order;
  const [adding, setAdding] = useState("");
  const [announcement, setAnnouncement] = useState("");
  const [group, onRemoval] = useRemoval<HTMLFieldSetElement>();
  const chosen = settings.rankedBy;
  const nameOf = (outcome: string) => outcomeName(outcome, declared);
  const change = (rankedBy: readonly string[]) => {
    onChange({ ...settings, rankedBy });
  };
  const rankable = declared.filter(
    ({ cardinality, base_type: type }) =>
      cardinality === "single" && (type === "integer" || type === "float"),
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
  const list = errorAt(refusal, rules, "/rank/outcomes");
  return (
    <fieldset ref={group} className="staff-group">
      <legend>{words.rank}</legend>
      <p>{chosen.length === 0 ? words.noRank : words.rankInOrder}</p>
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
          onMove={(from, to) => {
            const moved = [...chosen];
            const [item] = moved.splice(from, 1);
            if (item !== undefined) {
              moved.splice(to, 0, item);
              change(moved);
            }
          }}
        >
          {(outcome, index) => {
            const fault = errorAt(
              refusal,
              rules,
              `/rank/outcomes/${String(index)}`,
            ).errorMessage;
            return (
              <div className="staff-entry">
                <span>{nameOf(outcome)}</span>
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
                <Button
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
                  {words.removeRankOutcome(nameOf(outcome))}
                </Button>
              </div>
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
              value={adding}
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
            variant="secondary"
            buttons={[
              {
                label: words.addToRank,
                onPress: () => {
                  if (adding !== "") {
                    change([...chosen, adding]);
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
          isSelected={settings.rankShown}
          onChange={(rankShown) => {
            onChange({ ...settings, rankShown });
          }}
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
 * The outcomes the entries are ranked by, in order; `fixedBy` gives why
 * they no longer change.
 */
export function RankField({
  fixedBy,
  ...fields
}: OfferedRankProps & { readonly fixedBy: string | undefined }): ReactNode {
  const words = examinationsStrings.useStrings().examinations;
  const { rankedBy } = fields.settings;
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
              <li key={outcome}>
                {outcomeName(outcome, fields.offered.test?.outcomes ?? [])}
              </li>
            ))}
          </ol>
        </>
      )}
    </Fixed>
  );
}
