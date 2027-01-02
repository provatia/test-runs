/**
 * Entering candidate records from a list: what it would do is shown first, it
 * does that or nothing (`specs/platform/staff-interface/candidates` "List of
 * candidate records as it was shown"), and whoever holds a number under
 * another name is renamed only once that is asked for
 * (`specs/platform/candidates` "Names an import replaces").
 */
import type {
  Answer,
  ImportedCandidateRecords,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { type Operation, useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { Button, Checkbox, Row, Rows } from "../../components/index.ts";
import {
  AsRead,
  asSeparatedValues,
  ListEntry,
  ListSteps,
  type PreviewedList,
} from "../../forms/list-entry.tsx";
import { useStrings } from "../../locales/localization.tsx";
import {
  candidatesStrings,
  listEntryStrings,
} from "../../locales/part-strings.ts";
import { Page, type Parent } from "../../navigation/page.tsx";
import { useNavigate } from "../../navigation/routing.tsx";
import type { ListColumn, ReadList } from "../../spreadsheets/lists.ts";
import { useToast } from "../../toast.tsx";

const PATH = "/v1/candidate-records/import";

/** What a list would do. */
interface Looked {
  readonly would: ImportedCandidateRecords;
  /** The entity tag of what it found of its candidates. */
  readonly tag: string | undefined;
}

/** Asks the platform what the list of `rows` would do. */
async function look(
  operation: Operation,
  { columns, rows }: Pick<ReadList, "columns" | "rows">,
): Promise<Answer<Looked> | undefined> {
  const answer = await operation.answerTo<ImportedCandidateRecords>(
    "POST",
    `${PATH}?preview=true&replace_names=true`,
    { file: asSeparatedValues(columns, rows) },
  );
  return answer?.ok === true
    ? { ...answer, value: { would: answer.value, tag: answer.tag } }
    : answer;
}

/** Each of `counts` that is not 0, in its words. */
function said<Kind extends string>(
  counts: Readonly<Record<NoInfer<Kind>, number>>,
  words: Readonly<Record<Kind, (count: number) => string>>,
): string {
  return (Object.keys(words) as Kind[])
    .filter((kind) => counts[kind] > 0)
    .map((kind) => words[kind](counts[kind]))
    .join(" ");
}

/** The screen of what `list` would do. */
function ToEnter({
  list,
  parent,
  onLeave,
  onAnswer,
}: {
  readonly list: PreviewedList<Looked>;
  readonly parent: Parent;
  readonly onLeave: () => void;
  readonly onAnswer: (answer: Answer<unknown> | undefined) => void;
}): ReactNode {
  const strings = useStrings();
  const words = candidatesStrings.useStrings();
  const say = useToast();
  const navigate = useNavigate();
  const entering = useOperation();
  const looking = useOperation();
  const [isReplacing, setIsReplacing] = useState(false);
  const [isUnanswered, setIsUnanswered] = useState(false);
  const { file, columns, rows, preview } = list;
  const [{ would, tag }, setLooked] = useState(preview);
  const { renamed, score_reports: reports } = would;
  const names = new Map(
    rows.map(({ cells }) => [cells["reference"], cells["name"]]),
  );

  const renew = async () => {
    const answer = await look(looking, list);
    if (answer?.ok === true) {
      setLooked(answer.value);
      // The names it would replace may be others.
      setIsReplacing(false);
    } else {
      onAnswer(answer);
    }
  };
  const enter = async () => {
    if (renamed.length > 0 && !isReplacing) {
      setIsUnanswered(true);
      return;
    }
    const answer = await entering.answerTo<ImportedCandidateRecords>(
      "POST",
      isReplacing ? `${PATH}?replace_names=true` : PATH,
      { file: asSeparatedValues(columns, rows), changes: { tag, renew } },
    );
    onAnswer(answer);
    if (answer?.ok === true) {
      say(said(answer.value, words.imported));
      navigate(parent.to);
    }
  };
  return (
    <Page
      title={words.toImport(rows.length)}
      parent={{ ...parent, onFollow: onLeave }}
      lead={
        <p>
          {said({ ...would, renamed: renamed.length }, words.wouldImport)}{" "}
          {entering.refusal === undefined ? words.notYet(file) : null}
        </p>
      }
    >
      <div className="staff-section">
        <RefusalNotice
          refusal={entering.refusal}
          rules={{ precondition_failed: words.changedSince }}
        />
        <AsRead list={list} />
        {renamed.length === 0 ? null : (
          <>
            <h2>{words.otherNames(renamed.length)}</h2>
            <Rows
              label={words.otherNames(renamed.length)}
              rows={renamed}
              rowKey={({ reference }) => reference}
            >
              {({ reference, name }) => (
                <Row title={words.becomes(name, names.get(reference) ?? "")}>
                  {reference}
                </Row>
              )}
            </Rows>
            <Checkbox
              label={words.replaceNames(renamed.length)}
              description={words.replaceNamesConsequence(reports)}
              isSelected={isReplacing}
              onChange={(isChecked) => {
                setIsReplacing(isChecked);
                setIsUnanswered(false);
              }}
              {...(isUnanswered
                ? { errorMessage: words.replaceNamesRule }
                : {})}
            />
          </>
        )}
        <div className="staff-actions">
          <Button variant="primary" onPress={enter}>
            {words.import(rows.length)}
          </Button>
          <Button variant="text" onPress={onLeave}>
            {strings.cancel}
          </Button>
        </div>
      </div>
    </Page>
  );
}

export function ImportCandidates(): ReactNode {
  const strings = useStrings();
  const words = candidatesStrings.useStrings();
  const { headings, rules, own } = listEntryStrings.useStrings();
  const parent = { to: "/candidates", title: strings.areas.candidates };
  const columns: readonly ListColumn[] = (
    ["reference", "name", "groups"] as const
  ).map((id) => ({
    id,
    headings: [headings[id]],
    isOfSeveral: id === "groups",
    rule: rules[id],
    isRequired: id !== "groups",
  }));
  return (
    <ListEntry<Looked>
      parent={parent}
      columns={columns}
      rowKey="reference"
      check={look}
      confirm={(list, leave, answered) => (
        <ToEnter
          list={list}
          parent={parent}
          onLeave={leave}
          onAnswer={answered}
        />
      )}
    >
      {(choose, saidOfLast) => (
        <Page title={words.importTitle} parent={parent}>
          {saidOfLast}
          <ListSteps
            columns={columns}
            fileName={words.fileName}
            note={`${own} ${words.importNote}`}
            choose={choose("primary")}
          />
        </Page>
      )}
    </ListEntry>
  );
}
