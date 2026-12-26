/**
 * The questions of an examination answered right least often, whose keys
 * staff check before they release its results: how many chose the right
 * option of each, and how many the wrong one chosen most.
 */
import type { ReleaseCounts } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { Row, Rows } from "../../../components/index.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Link } from "../../../navigation/routing.tsx";
import { questionName } from "../question.ts";

type RightAnswers = ReleaseCounts["least_right"][number];
type CountedOption = NonNullable<NonNullable<RightAnswers["question"]>["key"]>;

/** What an option is called in a sentence: its letter, or else its words. */
function optionName({ label, text }: CountedOption): string {
  return label !== undefined && /^\p{L}$/u.test(label)
    ? label
    : `“${label ?? text ?? ""}”`;
}

/** The questions `counted`, or nothing where there are none. */
export function LeastRight({
  counted,
}: {
  readonly counted: readonly RightAnswers[];
}): ReactNode {
  const strings = examinationsStrings.useStrings();
  const words = strings.results.leastRight;
  const percent = new Intl.NumberFormat(useLanguage(), { style: "percent" });
  return counted.length === 0 ? null : (
    <section className="staff-section">
      <h2>{words.title}</h2>
      <p>{words.check}</p>
      <Rows
        label={words.title}
        rows={counted}
        rowKey={({ number, question }) => question?.item ?? String(number)}
      >
        {({ number, opened, right, question }) => {
          const numbered =
            number === undefined ? [] : [questionName({ number }, strings)];
          const { key, most_chosen_wrong: wrong } = question ?? {};
          return (
            <Row
              title={
                question === undefined ? (
                  numbered
                ) : (
                  <Link to={`/item-bank/${question.item}`}>
                    {[...numbered, question.title].join(": ")}
                  </Link>
                )
              }
              value={words.share(percent.format(right / opened))}
            >
              {key === undefined
                ? undefined
                : [
                    words.choseKey(key.chosen, optionName(key)),
                    ...(wrong === undefined
                      ? []
                      : [words.chose(wrong.chosen, optionName(wrong))]),
                  ].join(" ")}
            </Row>
          );
        }}
      </Rows>
    </section>
  );
}
