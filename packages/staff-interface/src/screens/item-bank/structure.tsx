/**
 * The test parts and sections of a test version, with their time limits and
 * the items each holds, so that a staff member compares a test with the
 * format of a testing programme (`specs/platform/item-bank` "Structure of a
 * test").
 */
import type { ContentDescription } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Table } from "../../components/index.ts";
import { shownDuration } from "../../language/time.ts";
import { itemBankStrings } from "../../locales/item-bank/strings.ts";
import { useLanguage } from "../../locales/localization.tsx";

/** The structure of a test, as its description gives it. */
type TestStructure = NonNullable<ContentDescription["structure"]>;

/** A section of a test part. */
type Section = TestStructure["parts"][number]["sections"][number];

/** The test parts and sections of `structure`. */
export function Structure({
  structure,
}: {
  readonly structure: TestStructure;
}): ReactNode {
  const { assembly, itemBank: words } = itemBankStrings.useStrings();
  const language = useLanguage();
  const limit = ({
    maximum_seconds: most,
    minimum_seconds: least,
  }: TestStructure["time_limits"]) =>
    [
      most === undefined ? words.noTimeLimit : shownDuration(most, language),
      ...(least === undefined
        ? []
        : [words.leastTime(shownDuration(least, language))]),
    ].join(", ");
  return (
    <section className="staff-section">
      <h2>{words.structure}</h2>
      <dl className="staff-facts">
        <dt>{words.testTimeLimit}</dt>
        <dd>{limit(structure.time_limits)}</dd>
      </dl>
      {structure.parts.map((part, index) => {
        const name = part.title ?? part.identifier;
        // The section a nested one is within: the nearest before it of one
        // depth less.
        const within = (section: Section) =>
          part.sections
            .slice(0, part.sections.indexOf(section))
            .findLast((before) => before.depth === section.depth - 1)?.title;
        return (
          <section key={index} className="staff-section">
            <h3>{words.partHeading(index + 1, name)}</h3>
            <dl className="staff-facts">
              <dt>{words.navigation}</dt>
              <dd>{assembly.navigations[part.navigation_mode].label}</dd>
              <dt>{words.timeLimit}</dt>
              <dd>{limit(part.time_limits)}</dd>
            </dl>
            <Table<Section>
              label={words.sectionsOf(name)}
              columns={[
                {
                  id: "title",
                  name: words.section,
                  isRowHeader: true,
                  cell: (section) => section.title,
                },
                ...(part.sections.some(({ depth }) => depth > 0)
                  ? [
                      {
                        id: "within",
                        name: words.within,
                        cell: (section: Section) => within(section) ?? "",
                      },
                    ]
                  : []),
                {
                  id: "items",
                  name: words.items,
                  cell: (section) =>
                    section.presented === undefined
                      ? String(section.item_references)
                      : words.presented(
                          section.presented,
                          section.item_references,
                        ),
                },
                {
                  id: "time",
                  name: words.timeLimit,
                  cell: (section) => limit(section.time_limits),
                },
              ]}
              rows={part.sections}
              rowKey={(section) => String(part.sections.indexOf(section))}
            />
          </section>
        );
      })}
    </section>
  );
}
