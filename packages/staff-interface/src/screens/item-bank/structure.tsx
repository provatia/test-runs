/**
 * How many questions a test gives, how long a candidate has, and how they
 * move through it, and the same of each of its sections where it has several,
 * so that a staff member compares it with the format of a testing programme
 * (`specs/platform/staff-interface/tests` "Whole of a test on its page").
 */
import { Fragment, type ReactNode } from "react";

import { Table } from "../../components/index.ts";
import { useLanguage } from "../../locales/localization.tsx";
import { itemBankStrings } from "../../locales/part-strings.ts";
import { shownDuration } from "../../time/shown.ts";
import {
  isLimited,
  type Moves,
  overviewOf,
  type Questions,
  type Row,
  type TestStructure,
} from "./sections.ts";

/** The title of `row`, set in as deep as it stands within others. */
function titleOf({ title, depth, within }: Row): ReactNode {
  return within === undefined
    ? title
    : Array.from({ length: depth }).reduce<ReactNode>(
        (inner) => <span className="staff-within">{inner}</span>,
        <>
          <span className="provatia-visually-hidden">{`${within}: `}</span>
          {title}
        </>,
      );
}

/** What the structure `structure` of a test says of it and of its sections. */
export function Structure({
  structure,
}: {
  readonly structure: TestStructure;
}): ReactNode {
  const { assembly, itemBank: words } = itemBankStrings.useStrings();
  const language = useLanguage();
  const given = ({ questions: held, questions_given: each }: Questions) =>
    each === undefined
      ? words.atMost(held)
      : each === held
        ? new Intl.NumberFormat(language).format(held)
        : words.presented(each, held);
  const time = ({
    maximum_seconds: most,
    minimum_seconds: least,
  }: Row["time_limits"]) =>
    [
      ...(most === undefined ? [] : [shownDuration(most, language)]),
      ...(least === undefined
        ? []
        : [words.leastTime(shownDuration(least, language))]),
    ].join(", ") || words.noTimeLimit;
  const moved = ({ mode, isOneWay }: Moves) =>
    [
      assembly.navigations[mode].label,
      ...(isOneWay && mode === "nonlinear" ? [assembly.said.closesBefore] : []),
    ].join(", ");

  const { questions, time_limits, moves, rows } = overviewOf(structure);
  const isTimed = rows.some((row) => isLimited(row.time_limits));
  const facts = [
    ...(questions === undefined ? [] : [[words.items, given(questions)]]),
    ...(isTimed && !isLimited(time_limits)
      ? []
      : [[words.testTimeLimit, time(time_limits)]]),
    ...(moves === undefined ? [] : [[words.navigation, moved(moves)]]),
  ];
  return (
    <>
      {facts.length === 0 ? null : (
        <dl className="staff-facts">
          {facts.map(([name, value]) => (
            <Fragment key={name}>
              <dt>{name}</dt>
              <dd>{value}</dd>
            </Fragment>
          ))}
        </dl>
      )}
      {rows.length === 1 ? null : (
        <section className="staff-section">
          <h2>{assembly.sections}</h2>
          <Table<Row>
            label={assembly.sections}
            columns={[
              {
                id: "title",
                name: words.section,
                isRowHeader: true,
                cell: titleOf,
              },
              {
                id: "items",
                name: words.items,
                cell: given,
              },
              ...(isTimed
                ? [
                    {
                      id: "time",
                      name: words.timeLimit,
                      cell: (row: Row) =>
                        row.depth > 0 && !isLimited(row.time_limits)
                          ? ""
                          : time(row.time_limits),
                    },
                  ]
                : []),
              ...(moves === undefined
                ? [
                    {
                      id: "moves",
                      name: words.navigation,
                      cell: (row: Row) =>
                        row.moves === undefined ? "" : moved(row.moves),
                    },
                  ]
                : []),
            ]}
            rows={rows}
            rowKey={(row) => String(rows.indexOf(row))}
          />
        </section>
      )}
    </>
  );
}
