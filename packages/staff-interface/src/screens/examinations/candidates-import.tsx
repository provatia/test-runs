/**
 * The list of an examination's candidates as a file: who is in it but not yet
 * entered is, and what the test needs of each is set. What a list would
 * change is shown first, from what to what, and done as it was shown or not
 * at all; the same list may be entered again at any time
 * (`specs/platform/entries` "List of candidates").
 */
import type {
  Answer,
  Entry,
  ExaminationInFull,
  TakenList,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { type Operation, useOperation } from "../../api/operation.ts";
import { errorAt } from "../../api/refusal.tsx";
import {
  Button,
  type ButtonVariant,
  Highlight,
  Row,
  Rows,
  TextField,
} from "../../components/index.ts";
import { OTHER_HEADINGS } from "../../forms/column-names.ts";
import { saveFile } from "../../forms/file-button.tsx";
import { Form } from "../../forms/form.tsx";
import {
  AsRead,
  ListEntry,
  type PreviewedList,
} from "../../forms/list-entry.tsx";
import { plain } from "../../language/entered-text.ts";
import { useLanguage, useStrings } from "../../locales/localization.tsx";
import {
  candidatesStrings,
  examinationsStrings,
  listEntryStrings,
} from "../../locales/part-strings.ts";
import { Page, type Parent } from "../../navigation/page.tsx";
import {
  compared,
  type ListColumn,
  type ListRow,
  spelled,
  writeList,
} from "../../spreadsheets/lists.ts";
import { useToast } from "../../toast.tsx";
import {
  calledOf,
  type CandidateNeeds,
  choiceOf,
  type ChosenPart,
  chosenParts,
  enteredScore,
  type NeededScore,
  useScores,
} from "./needs.tsx";
import { ownRoom, type Reach } from "./reach.ts";
import { roomsOf } from "./rooms/rooms.ts";
import { WayToGroups } from "./way-to-groups.tsx";

/** The most candidates that one request enters. */
const CANDIDATES_AT_ONCE = 1000;

/** The changes that are shown of a list, from its first. */
const CHANGES_SHOWN = 100;

/** The reason that a list gives for the released scores it changes. */
const REASON = "/reason";

const NO_NEEDS: CandidateNeeds = { scores: [], parts: [] };

/** What stands in a list in the place of a score that a candidate has not. */
const NONE = "-";

/** The score `needed` that `text` of a list gives, `null` for none. */
function listedScore(
  text: string,
  needed: NeededScore,
): number | null | undefined {
  return text === NONE ? null : enteredScore(text, needed);
}

/** An entry as it was before a list changed it. */
type ReplacedEntry = TakenList["changes"][number];

/** What a list changes of one candidate. */
interface Difference {
  /** What is changed. */
  readonly label: string;
  readonly from: string;
  readonly to: string;
  readonly isScore: boolean;
}

/** What the screen of an examination's candidates needs of their list. */
export interface CandidateList {
  readonly columns: readonly ListColumn[];
  /** Saves `entries` as a list that may be entered again. */
  readonly save: (entries: readonly Entry[]) => Promise<void>;
  /** The button that chooses a file. */
  readonly choose: (variant: ButtonVariant) => ReactNode;
  /** What is said of the file chosen last. */
  readonly said: ReactNode;
}

function scoreColumn(identifier: string): string {
  return `outcomes/${identifier}`;
}

/** How a list names a score or a part. */
type Naming = (named: Parameters<typeof calledOf>[0]) => string;

/**
 * How a list names each of `all`: as the test calls it, or by its identifier
 * where the test calls another so too, or the name would be read as two.
 */
function namingOf(all: readonly Parameters<typeof calledOf>[0][]): Naming {
  const names = all.map(
    (each) => new Set([calledOf(each), each.identifier].map(compared)),
  );
  return (named) => {
    const name = calledOf(named);
    const isItsOwn =
      !name.includes(";") &&
      names.filter((each) => each.has(compared(name))).length === 1;
    return isItsOwn ? name : named.identifier;
  };
}

/**
 * The parts of `parts` that `text` names as `naming` does or by identifier,
 * with `;` between two, unless it names something else.
 */
function partsNamed(
  text: string,
  parts: readonly ChosenPart[],
  naming: Naming,
): readonly string[] | undefined {
  const found = text
    .split(";")
    .map(compared)
    .filter((name) => name !== "")
    .map((name) =>
      parts.find((part) =>
        [naming(part), part.identifier].some((each) => compared(each) === name),
      ),
    );
  return found.every((part) => part !== undefined)
    ? found.map(({ identifier }) => identifier)
    : undefined;
}

/**
 * The rooms among `brought` and `held` that differ in capitals, spaces, or
 * joiners alone, one of `brought` among them, those alike beside each other.
 */
function alikeAmong(
  brought: readonly string[],
  held: readonly string[],
): readonly string[] {
  const spellings = new Map<string, readonly string[]>();
  for (const room of [...held, ...brought]) {
    const name = plain(compared(room)).replaceAll(" ", "");
    spellings.set(name, [...(spellings.get(name) ?? []), room]);
  }
  return [...spellings.values()]
    .filter(
      (alike) =>
        alike.length > 1 && alike.some((room) => brought.includes(room)),
    )
    .flat();
}

/** What a list would do, or did. */
interface Looked extends TakenList {
  /**
   * The entity tag of what each part of it, as it is sent, found of its
   * candidates.
   */
  readonly tags: readonly (string | undefined)[];
}

/** What `answers` did together, each of which came with its tag of `tags`. */
function together(answers: readonly TakenList[], tags: Looked["tags"]): Looked {
  const all = (count: keyof Omit<TakenList, "changes">) =>
    answers.reduce((sum, answer) => sum + answer[count], 0);
  return {
    entered: all("entered"),
    registered: all("registered"),
    released: all("released"),
    unchanged: all("unchanged"),
    withdrawn: all("withdrawn"),
    changes: answers.flatMap(({ changes }) => changes),
    tags,
  };
}

/** What a list did of which no part was taken. */
const NOTHING_DONE = together([], []);

/**
 * The refusal `answer` of the part of a list that starts at `from`, by the
 * list's places.
 */
function ofWhole(
  answer: Answer<never> | undefined,
  from: number,
): Answer<never> | undefined {
  if (answer?.ok !== false || answer.problem?.errors === undefined) {
    return answer;
  }
  const errors = answer.problem.errors.map((entry) =>
    "field" in entry
      ? {
          ...entry,
          field: entry.field.replace(
            /^\/candidates\/(\d+)/,
            (_, at: string) => `/candidates/${String(Number(at) + from)}`,
          ),
        }
      : entry,
  );
  return { ...answer, problem: { ...answer.problem, errors } };
}

/** What a list that is sent was looked at as. */
interface SentOn extends Pick<Looked, "tags"> {
  /**
   * Looks at it again, since something was changed, once the parts before the
   * one that is refused did `done`.
   */
  readonly renew: (done: Looked) => Promise<void>;
}

/** What came of sending a list. */
interface Sent {
  /** The answer to the part sent last. */
  readonly answer: Answer<unknown> | undefined;
  /** What the parts that were taken did, or would do. */
  readonly done: Looked;
}

/** The screen of what `list` would do. */
function ToTake({
  list: read,
  newRooms,
  alikeRooms,
  usualRoom,
  nameOf,
  differencesOf,
  parent,
  send,
  onLeave,
  onSent,
}: {
  readonly list: PreviewedList<Looked>;
  /** The rooms in it that the examination does not have, where it has others. */
  readonly newRooms: readonly string[];
  /** The rooms that it brings, and those they differ from in capitals or spaces alone. */
  readonly alikeRooms: readonly string[];
  /** The room of those whom it gives none, if they go to one. */
  readonly usualRoom: string | undefined;
  /** The name of the candidate with `reference`. */
  readonly nameOf: (reference: string) => string;
  /** What `row` changes of an entry that was as `before`. */
  readonly differencesOf: (
    before: ReplacedEntry,
    row: ListRow,
  ) => readonly Difference[];
  readonly parent: Parent;
  readonly send: (
    operation: Operation,
    rows: readonly ListRow[],
    members: object,
    on?: SentOn,
  ) => Promise<Sent>;
  readonly onLeave: () => void;
  readonly onSent: (sent: Sent) => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { becomes, notYet } = candidatesStrings.useStrings();
  const { others, headings } = listEntryStrings.useStrings();
  const groupNames = new Set(
    [headings.groups, ...OTHER_HEADINGS.groups].map(spelled),
  );
  const names = new Intl.ListFormat(useLanguage());
  const say = useToast();
  const taking = useOperation();
  const looking = useOperation();
  const [reason, setReason] = useState("");
  const { file, rows, preview } = read;
  const [looked, setLooked] = useState(preview);
  /** What was done of it before a part was refused. */
  const [done, setDone] = useState(NOTHING_DONE);
  const { entered, registered, unchanged, withdrawn, released, changes } =
    looked;
  const { list } = words;
  const { problems } = strings;
  const until = (why: string) =>
    `${list.entered(done.entered, done.changes.length)} ${why}`;
  const rules = {
    [REASON]: words.scoreReasonRule,
    precondition_failed: until(list.changedSince),
    examination_changed: until(problems.examination_changed),
    examination_closed: until(problems.examination_closed),
  };
  const reasonError = errorAt(taking.refusal, rules, REASON);
  const asksReason = released > 0 || "errorMessage" in reasonError;

  const byReference = new Map(rows.map((row) => [row.cells["reference"], row]));
  const changed = changes.map((before) => {
    const row = byReference.get(before.reference);
    return {
      reference: before.reference,
      differences: row === undefined ? [] : differencesOf(before, row),
    };
  });
  const differences = changed.flatMap((each) => each.differences);
  const [label = "", ...otherLabels] = new Set(
    differences.map((each) => each.label),
  );
  const areScores = differences.every(({ isScore }) => isScore);
  const isOneScore = areScores && otherLabels.length === 0;
  const would = [
    ...(entered === 0 ? [] : [list.wouldEnter(entered)]),
    ...(changes.length === 0
      ? []
      : [
          isOneScore
            ? list.wouldChangeScores(changes.length, label)
            : list.wouldChange(changes.length),
        ]),
  ];
  const isNothing = would.length === 0;

  const renew = async (before: Looked) => {
    setDone(before);
    const { answer, done: found } = await send(looking, rows, {
      preview: true,
    });
    if (answer?.ok === true) {
      setLooked(found);
    } else {
      onSent({ answer, done: before });
    }
  };
  const take = async () => {
    if (asksReason && reason.trim() === "") {
      taking.refuse(REASON);
      return;
    }
    const sent = await send(
      taking,
      rows,
      asksReason ? { reason: reason.trim() } : {},
      { tags: looked.tags, renew },
    );
    onSent(sent);
    if (sent.answer?.ok === true) {
      const { entered: come, changes: made, unchanged: same } = sent.done;
      // A list whose first answer was lost is held already.
      say(
        come + made.length === 0
          ? list.same(same)
          : list.entered(come, made.length),
      );
      onLeave();
    }
  };
  return (
    <Page
      title={isNothing ? list.wouldChangeNothing : would.join(", ")}
      parent={{ ...parent, onFollow: onLeave }}
      lead={
        <p>
          {[
            ...(registered === 0 ? [] : [list.registers(registered)]),
            ...(unchanged === 0 ? [] : [list.same(unchanged)]),
            ...(withdrawn === 0 ? [] : [list.stayWithdrawn(withdrawn)]),
            ...(isNothing || taking.refusal !== undefined
              ? []
              : [notYet(file)]),
          ].join(" ")}
        </p>
      }
    >
      <Form operation={taking} rules={rules} layout="section" onSubmit={take}>
        <AsRead list={read} />
        {read.unread.some(
          ({ kind, name }) =>
            kind === "heading" && groupNames.has(spelled(name)),
        ) ? (
          <WayToGroups>{list.groupsUnread}</WayToGroups>
        ) : null}
        {newRooms.length === 0 ? null : (
          <p>
            <Highlight>
              {list.newRooms(newRooms.length, names.format(newRooms))}
            </Highlight>
          </p>
        )}
        {alikeRooms.length === 0 ? null : (
          <p>
            <Highlight>
              {list.alikeRooms(
                names.format(alikeRooms.map((room) => `“${room}”`)),
              )}
            </Highlight>
          </p>
        )}
        {usualRoom === undefined ? null : <p>{list.usualRoom(usualRoom)}</p>}
        {changed.length === 0 ? null : (
          <>
            <h2>{list.changes}</h2>
            <Rows
              label={list.changes}
              rows={changed.slice(0, CHANGES_SHOWN)}
              rowKey={({ reference }) => reference}
            >
              {(each) => (
                <Row
                  title={nameOf(each.reference)}
                  value={each.differences.map(({ label: of, from, to }) => (
                    <div key={of}>
                      <span
                        className={
                          isOneScore ? "provatia-visually-hidden" : undefined
                        }
                      >
                        <span lang="">{of}</span>:{" "}
                      </span>
                      {becomes(from || list.nothing, to || list.nothing)}
                    </div>
                  ))}
                >
                  {each.reference}
                </Row>
              )}
            </Rows>
          </>
        )}
        {changed.length > CHANGES_SHOWN ? (
          <p>{others(changed.length - CHANGES_SHOWN)}</p>
        ) : null}
        {asksReason ? (
          <TextField
            label={words.scoreReason}
            description={words.scoreReasonDescription}
            autoComplete="off"
            value={reason}
            onChange={setReason}
            {...reasonError}
          />
        ) : null}
        {isNothing ? null : (
          <div className="staff-actions">
            <Button variant="primary" type="submit">
              {changes.length === 0
                ? list.enter(entered)
                : entered > 0
                  ? list.enterAndChange(entered, changes.length)
                  : areScores
                    ? list.changeScores(differences.length)
                    : list.change(changes.length)}
            </Button>
            <Button variant="text" onPress={onLeave}>
              {strings.cancel}
            </Button>
          </div>
        )}
      </Form>
    </Page>
  );
}

/**
 * The screen `children` of the candidates of `examination`, or that of what a
 * list of them that is chosen there would do.
 */
export function CandidatesImport({
  examination,
  entries,
  me,
  onTaken,
  children,
}: {
  readonly examination: ExaminationInFull;
  /** The entries, as they are read. */
  readonly entries: readonly Entry[];
  readonly me: Reach;
  /** Reads the entries and the examination again. */
  readonly onTaken: () => void;
  readonly children: (list: CandidateList) => ReactNode;
}): ReactNode {
  const { headings, rules } = listEntryStrings.useStrings();
  const words = examinationsStrings.useStrings().examinations;
  const { written, listRuleOf } = useScores();
  const language = useLanguage();
  const titles = new Intl.ListFormat(language);
  const needs = examination.candidate_needs ?? NO_NEEDS;
  const scores = me.scopes.includes("results:write") ? needs.scores : [];
  const scoreName = namingOf(scores);
  const partName = namingOf(needs.parts);
  const columns: readonly ListColumn[] = [
    {
      id: "reference",
      headings: [headings.reference],
      rule: rules.reference,
      isRequired: true,
    },
    {
      id: "name",
      headings: [headings.name],
      rule: words.list.nameRule,
    },
    { id: "room", headings: [headings.room], rule: rules.room },
    ...scores.map((needed) => ({
      id: scoreColumn(needed.identifier),
      headings: [scoreName(needed), needed.identifier] as const,
      rule: listRuleOf(needed),
      isAccepted: (content: string) =>
        content === "" || listedScore(content, needed) !== undefined,
      isNumber: true,
    })),
    ...(needs.parts.length === 0
      ? []
      : [
          {
            id: "context_values",
            headings: [headings.context_values] as const,
            rule: words.list.partsRule(
              titles.format(needs.parts.map(partName)),
            ),
            isAccepted: (content: string) =>
              partsNamed(content, needs.parts, partName) !== undefined,
          },
        ]),
  ];

  const names = new Map(
    entries.map(({ reference, name }) => [reference, name]),
  );
  const own = ownRoom(me, examination);
  /** Whether `cells` enter a candidate anew, and give no room. */
  const lacksRoom = ({ room = "", reference }: ListRow["cells"]) =>
    room === "" && !names.has(reference);
  /** What `cells` say of a candidate: an empty one says nothing. */
  const saidBy = ({ cells }: ListRow) => ({
    room: lacksRoom(cells) ? own : (cells["room"] ?? ""),
    parts:
      partsNamed(cells["context_values"] ?? "", needs.parts, partName) ?? [],
    scores: scores.flatMap((needed) => {
      const score = listedScore(
        cells[scoreColumn(needed.identifier)] ?? "",
        needed,
      );
      return score === undefined ? [] : [{ needed, score }];
    }),
  });
  const candidateOf = (row: ListRow) => {
    const { room, parts, scores: given } = saidBy(row);
    const { reference = "", name = "" } = row.cells;
    return {
      reference,
      ...(name === "" ? {} : { name }),
      ...(room === "" ? {} : { room }),
      ...(parts.length === 0 ? {} : { context_values: choiceOf(needs, parts) }),
      ...(given.length === 0
        ? {}
        : {
            outcomes: Object.fromEntries(
              given.map(({ needed, score }) => [needed.identifier, score]),
            ),
          }),
    };
  };
  const differencesOf = (
    before: ReplacedEntry,
    row: ListRow,
  ): readonly Difference[] => {
    const { room, parts, scores: given } = saidBy(row);
    const chosen = (each: Pick<Entry, "context_values">) =>
      titles.format(chosenParts(needs, each, examination).map(partName));
    const from = chosen(before);
    const to = chosen({ context_values: choiceOf(needs, parts) });
    return [
      ...given
        .filter(
          ({ needed, score }) => before.outcomes[needed.identifier] !== score,
        )
        .map(({ needed, score }) => ({
          label: scoreName(needed),
          from: written(before.outcomes[needed.identifier]),
          to:
            score === null
              ? words.noScoreOf(scoreName(needed))
              : written(score),
          isScore: true,
        })),
      ...(room === "" || room === before.room
        ? []
        : [
            {
              label: words.room,
              from: before.room ?? "",
              to: room,
              isScore: false,
            },
          ]),
      ...(parts.length === 0 || from === to
        ? []
        : [{ label: words.chosenParts, from, to, isScore: false }]),
    ];
  };
  const send = async (
    operation: Operation,
    rows: readonly ListRow[],
    members: object,
    on?: SentOn,
  ): Promise<Sent> => {
    const candidates = rows.map(candidateOf);
    const taken: TakenList[] = [];
    const tags: (string | undefined)[] = [];
    let last: Answer<TakenList> | undefined;
    for (let from = 0; from < rows.length; from += CANDIDATES_AT_ONCE) {
      const answer = await operation.answerTo<TakenList>(
        "POST",
        `/v1/examinations/${examination.id}/entries/import`,
        {
          body: {
            ...members,
            candidates: candidates.slice(from, from + CANDIDATES_AT_ONCE),
          },
          ...(on === undefined
            ? {}
            : {
                changes: {
                  tag: on.tags[taken.length],
                  renew: () => on.renew(together(taken, tags)),
                },
              }),
        },
      );
      if (answer?.ok !== true) {
        return { answer: ofWhole(answer, from), done: together(taken, tags) };
      }
      last = answer;
      taken.push(answer.value);
      tags.push(answer.tag);
    }
    return { answer: last, done: together(taken, tags) };
  };
  const save = async (listed: readonly Entry[]) => {
    const workbook = await writeList(
      columns,
      listed.map((entry) => [
        entry.reference,
        entry.name,
        entry.room ?? "",
        ...scores.map(({ identifier }) => {
          const score = entry.outcomes?.[identifier];
          return score === null ? NONE : score;
        }),
        chosenParts(needs, entry, examination).map(partName).join("; "),
      ]),
    );
    saveFile(workbook, `${words.list.fileName} ${examination.title}.xlsx`);
  };
  const rooms = roomsOf(examination, [], language).map(({ name }) => name);
  const newRoomsOf = (rows: readonly ListRow[]) =>
    [...new Set(rows.map(({ cells }) => cells["room"] ?? ""))].filter(
      (room) => room !== "" && !rooms.includes(room),
    );
  const parent = {
    to: `/examinations/${examination.id}/candidates`,
    title: words.entries,
  };
  return (
    <ListEntry<Looked>
      parent={parent}
      columns={columns}
      rowKey="reference"
      check={async (checking, { rows }) => {
        const { answer, done } = await send(checking, rows, { preview: true });
        return answer?.ok === true ? { ok: true, value: done } : answer;
      }}
      confirm={(list, leave, answered) => (
        <ToTake
          list={list}
          newRooms={rooms.length === 0 ? [] : newRoomsOf(list.rows)}
          alikeRooms={alikeAmong(newRoomsOf(list.rows), rooms)}
          usualRoom={
            own !== "" && list.rows.some(({ cells }) => lacksRoom(cells))
              ? own
              : undefined
          }
          nameOf={(reference) => names.get(reference) ?? reference}
          differencesOf={differencesOf}
          parent={parent}
          send={send}
          onLeave={leave}
          onSent={({ answer, done }) => {
            // Of a long list, the parts before a refused one are taken.
            onTaken();
            answered(
              answer,
              words.list.entered(done.entered, done.changes.length),
            );
          }}
        />
      )}
    >
      {(choose, said) => children({ columns, save, choose, said })}
    </ListEntry>
  );
}
