/**
 * Entering a list from a file: an empty list to fill in, the button that
 * chooses the filled one, then either each fault of it, by its place in the
 * spreadsheet, what stands there, and what may, or what it would do, for the
 * staff member to have it done (`specs/platform/staff-interface/actions`
 * "Lists entered from a file").
 */
import type { Answer, RequestOptions } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { type Operation, useOperation } from "../api/operation.ts";
import { RefusalNotice } from "../api/refusal.tsx";
import {
  Button,
  type ButtonVariant,
  FileField,
  Notice,
  Row,
  Rows,
  Table,
} from "../components/index.ts";
import { focusHeading } from "../heading.ts";
import { isNamed } from "../language/named.ts";
import { useLanguage } from "../locales/localization.tsx";
import { listEntryStrings } from "../locales/part-strings.ts";
import { Page, type Parent } from "../navigation/page.tsx";
import {
  faultAt,
  LIST_TYPES,
  type ListColumn,
  type ListFault,
  type ListRow,
  readList,
  writeList,
} from "../spreadsheets/lists.ts";
import { writeSeparatedValues } from "../spreadsheets/separated-values.ts";
import { saveFile } from "./file-button.tsx";

/** The faults a refused list shows, from its first. */
const FAULTS_SHOWN = 100;

/** A list that was read, and what the platform would do with it. */
export interface PreviewedList<Preview> {
  /** The name of the file. */
  readonly file: string;
  readonly rows: readonly ListRow[];
  readonly preview: Preview;
}

/** A list that is refused. */
interface RefusedList {
  readonly file: string;
  /** How many rows it has below its headings. */
  readonly count: number;
  readonly faults: readonly ListFault[];
}

/** `rows` as the file of comma-separated values that the API reads. */
export function asSeparatedValues(
  columns: readonly ListColumn[],
  rows: readonly ListRow[],
): NonNullable<RequestOptions["file"]> {
  const text = writeSeparatedValues([
    columns.map(({ id }) => id),
    ...rows.map(({ cells }) => columns.map(({ id }) => cells[id] ?? "")),
  ]);
  return { content: new Blob([text]), mediaType: "text/csv" };
}

/**
 * The fault of each of `rows` that `answer` refuses, by its number or by its
 * place in the request, in the column of `columns` it names, or whose member
 * it is within.
 */
function faultsOf(
  answer: Answer<unknown> | undefined,
  columns: readonly ListColumn[],
  rows: readonly ListRow[],
): readonly ListFault[] {
  const errors = answer?.ok === false ? answer.problem?.errors : undefined;
  return (errors ?? []).flatMap((entry) => {
    const [, at, member] =
      "field" in entry
        ? (/^\/candidates\/(\d+)\/(.+)$/.exec(entry.field) ?? [])
        : "row" in entry
          ? [undefined, String(entry.row - 1), entry.column_name]
          : [];
    const row = at === undefined ? undefined : rows[Number(at)];
    const column = columns.find(
      ({ id }) => id === member || member?.startsWith(`${id}/`) === true,
    );
    return row === undefined || column === undefined
      ? []
      : [faultAt(row, column)];
  });
}

/** `found` and what `added` holds besides, in the order of the rows. */
function together(
  found: readonly ListFault[],
  added: readonly ListFault[],
): readonly ListFault[] {
  const isFound = ({ row, column }: ListFault) =>
    found.some((each) => each.row === row && each.column === column);
  return [...found, ...added.filter((each) => !isFound(each))].sort(
    (one, other) => one.row - other.row,
  );
}

/** The columns `columns`, each found by its heading in every language. */
async function inEveryLanguage(
  columns: readonly ListColumn[],
): Promise<readonly ListColumn[]> {
  const words = await Promise.all(
    (["en", "id"] as const).map(listEntryStrings.load),
  );
  return columns.map((column) => ({
    ...column,
    headings: [
      ...column.headings,
      ...words.flatMap(({ headings }) =>
        isNamed(headings, column.id) ? [headings[column.id]] : [],
      ),
    ],
  }));
}

/** The screen of a list that is refused. */
function Refused({
  refused: { file, count, faults },
  parent,
  choose,
}: {
  readonly refused: RefusedList;
  readonly parent: Parent;
  readonly choose: ReactNode;
}): ReactNode {
  const words = listEntryStrings.useStrings();
  const shown = faults.slice(0, FAULTS_SHOWN);
  return (
    <Page
      title={words.toCorrect(new Set(faults.map(({ row }) => row)).size)}
      parent={parent}
      lead={
        <p>
          {count === 0
            ? words.nothingEntered(file)
            : words.ofLines(count, file)}
        </p>
      }
    >
      <div className="staff-section">
        <Table<ListFault>
          label={words.toCorrect(faults.length)}
          columns={[
            {
              id: "row",
              name: words.row,
              isRowHeader: true,
              cell: ({ row }) => row,
            },
            { id: "column", name: words.column, cell: ({ column }) => column },
            {
              id: "content",
              name: words.content,
              cell: ({ content }) => content,
            },
            {
              id: "accepted",
              name: words.accepted,
              cell: ({ accepted }) => accepted,
            },
          ]}
          rows={shown}
          rowKey={({ row, column, accepted }) =>
            `${String(row)} ${column} ${accepted}`
          }
        />
        {faults.length > shown.length ? (
          <p>{words.others(faults.length - shown.length)}</p>
        ) : null}
        {choose}
      </div>
    </Page>
  );
}

/**
 * The screen from which a list is entered, then that of what was found of the
 * list.
 */
export function ListEntry<Preview>({
  parent,
  columns,
  rowKey,
  check,
  confirm,
  children,
}: {
  /** The screen to which one that is of a list leads back. */
  readonly parent: Parent;
  readonly columns: readonly ListColumn[];
  /** The column in which no two rows hold the same, if one is. */
  readonly rowKey?: string;
  /** What the platform answers that `rows` would do. */
  readonly check: (
    operation: Operation,
    rows: readonly ListRow[],
  ) => Promise<Answer<Preview> | undefined>;
  /**
   * The screen of what a list would do, which calls `leave` to enter none,
   * and `answered` with the answer to entering it, whose faults are then
   * shown.
   */
  readonly confirm: (
    list: PreviewedList<Preview>,
    leave: () => void,
    answered: (answer: Answer<unknown> | undefined) => void,
  ) => ReactNode;
  /**
   * The screen while no list is read, with the button that chooses one, by
   * its variant, and what is said of the last one chosen.
   */
  readonly children: (
    choose: (variant: ButtonVariant) => ReactNode,
    said: ReactNode,
  ) => ReactNode;
}): ReactNode {
  const words = listEntryStrings.useStrings();
  const language = useLanguage();
  const checking = useOperation();
  const [isReading, setIsReading] = useState(false);
  const [problem, setProblem] = useState<string>();
  const [found, setFound] = useState<RefusedList | PreviewedList<Preview>>();
  const show = (list: typeof found) => {
    setFound(list);
    focusHeading();
  };

  const read = async (file: File): Promise<typeof found> => {
    const either = new Intl.ListFormat(language, { type: "disjunction" });
    const { rows, faults: own } = await readList(
      file,
      await inEveryLanguage(columns),
      rowKey,
      {
        oneOf: (headings) => either.format(headings),
        missing: words.missing,
        alsoAt: words.alsoAt,
        quote: words.quote,
      },
    );
    if (rows.length === 0 && own.length === 0) {
      setProblem(words.noRows);
      return undefined;
    }
    const answer = rows.length === 0 ? undefined : await check(checking, rows);
    const faults = together(own, faultsOf(answer, columns, rows));
    if (faults.length > 0) {
      checking.refuse();
      return { file: file.name, count: rows.length, faults };
    }
    return answer?.ok === true
      ? { file: file.name, rows, preview: answer.value }
      : undefined;
  };
  const take = async (file: File) => {
    setProblem(undefined);
    checking.refuse();
    setIsReading(true);
    try {
      const list = await read(file);
      if (list !== undefined) {
        show(list);
      }
    } catch {
      setProblem(words.unreadable);
    } finally {
      setIsReading(false);
    }
  };
  const leave = () => {
    show(undefined);
  };

  const chooser = (label: string) => (variant: ButtonVariant) => (
    <FileField
      label={label}
      variant={variant}
      acceptedFileTypes={LIST_TYPES}
      {...(problem === undefined ? {} : { errorMessage: problem })}
      onSelect={take}
    />
  );
  const said = isReading ? (
    <Notice>{words.reading}</Notice>
  ) : (
    <RefusalNotice refusal={checking.refusal} />
  );
  return found === undefined ? (
    children(chooser(words.enter), said)
  ) : "faults" in found ? (
    <Refused
      refused={found}
      parent={{ ...parent, onFollow: leave }}
      choose={
        <>
          {said}
          {chooser(words.chooseCorrected)("primary")}
        </>
      }
    />
  ) : (
    confirm(found, leave, (answer) => {
      const { file, rows } = found;
      const faults = faultsOf(answer, columns, rows);
      if (faults.length > 0) {
        show({ file, count: rows.length, faults });
      }
    })
  );
}

/** How a list is entered: the empty one, and the button of the filled one. */
export function ListSteps({
  columns,
  fileName,
  note,
  choose,
}: {
  readonly columns: readonly ListColumn[];
  /** The name an empty list is saved under, without its extension. */
  readonly fileName: string;
  /** What is to be known of the list besides the files it may be. */
  readonly note?: string;
  readonly choose: ReactNode;
}): ReactNode {
  const words = listEntryStrings.useStrings();
  const list = new Intl.ListFormat(useLanguage());
  const headings = columns.map(({ headings: [heading] }) => heading);
  const steps = [
    {
      title: words.empty,
      note: words.emptyNote(list.format(headings)),
      action: (
        <Button
          onPress={async () =>
            saveFile(await writeList(columns), `${fileName}.xlsx`)
          }
        >
          {words.downloadEmpty}
        </Button>
      ),
    },
    {
      title: words.filled,
      note:
        note === undefined ? words.filledNote : `${words.filledNote} ${note}`,
      action: choose,
    },
  ];
  return (
    <Rows label={words.steps} rows={steps} rowKey={({ title }) => title}>
      {(step) => (
        <Row title={step.title} actions={step.action}>
          {step.note}
        </Row>
      )}
    </Rows>
  );
}
