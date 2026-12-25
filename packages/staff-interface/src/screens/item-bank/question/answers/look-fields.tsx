/** How the answers of a question look, said in a few words until opened. */
import type { ReactNode } from "react";

import { Select, TextField } from "../../../../components/index.ts";
import { Details } from "../../../../forms/form.tsx";
import { questionStrings } from "../../../../locales/question/strings.ts";
import type { DraftLook } from "./asked.ts";
import type { RowsProps } from "./fields.tsx";
import { type LookSetting, lookSettings } from "./look.ts";

/** The most columns the options stand in. */
const MAX_COLUMNS = 5;

/** The look of the answers of `draft`, where its kind has any. */
export function LookOfAnswers({
  draft,
  place,
  faults,
  onChange,
}: RowsProps): ReactNode {
  const { look: words } = questionStrings.useStrings();
  const { look } = draft;
  const settings = lookSettings(draft);
  const change = (changed: Partial<DraftLook>) => {
    onChange({ look: { ...look, ...changed } });
  };
  const sizeOf = (name: "width" | "lines") => ({
    label: words[name],
    description: words.usual,
    value: look[name],
    onChange: (typed: string) => {
      change({ [name]: typed });
    },
  });
  const fields: Readonly<Record<LookSetting, () => ReactNode>> = {
    labels: () => (
      <Select
        label={words.labels}
        options={(
          ["none", "numbers", "small_letters", "capital_letters"] as const
        ).map((value) => ({ value, label: words.labelled[value] }))}
        value={look.labels ?? "none"}
        onChange={(labels) => {
          change({ labels });
        }}
      />
    ),
    columns: () => (
      <Select
        label={words.columns}
        description={words.columnsDescription}
        options={Array.from({ length: MAX_COLUMNS }, (_, index) => ({
          value: String(index + 1),
          label: String(index + 1),
        }))}
        value={String(look.columns ?? 1)}
        onChange={(columns) => {
          change({ columns: Number(columns) });
        }}
      />
    ),
    words_side: () => (
      <Select
        label={words.wordsSide}
        options={(["top", "bottom", "left", "right"] as const).map((value) => ({
          value,
          label: words.sides[value],
        }))}
        value={look.words_side ?? "top"}
        onChange={(words_side) => {
          change({ words_side });
        }}
      />
    ),
    width: () => (
      <TextField
        inputMode="numeric"
        autoComplete="off"
        {...sizeOf("width")}
        {...faults.at(place("look"))}
      />
    ),
    lines: () => (
      <TextField
        inputMode="numeric"
        autoComplete="off"
        {...sizeOf("lines")}
        {...faults.at(place("look"))}
      />
    ),
  };
  const said: Readonly<Record<LookSetting, string>> = {
    labels: words.labelled[look.labels ?? "none"],
    columns: words.inColumns(look.columns ?? 1),
    words_side: words.wordsAt[look.words_side ?? "top"],
    width: look.width.trim() === "" ? "" : words.characters(look.width.trim()),
    lines: look.lines.trim() === "" ? "" : words.high(look.lines.trim()),
  };
  const isUsual =
    (look.labels ?? "none") === "none" && (look.columns ?? 1) === 1;
  const value =
    isUsual && settings.includes("labels")
      ? ""
      : settings
          .map((setting) => said[setting])
          .filter((each) => each !== "")
          .join(" \u00b7 ");
  return settings.length === 0 ? null : (
    <Details
      label={words.title}
      value={value === "" ? words.isUsual : value}
      refusal={undefined}
    >
      <div id={place("look")} className="staff-question-numbers">
        {settings.map((setting) => (
          <div key={setting}>{fields[setting]()}</div>
        ))}
      </div>
    </Details>
  );
}
