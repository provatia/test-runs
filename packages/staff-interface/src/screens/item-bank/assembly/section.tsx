/**
 * A section of an assembly: its title, where the test has others, its items
 * in their order, or the question set in its place, and its settings.
 */
import type { ListedContent } from "@provatia/platform-client";
import { memo, type ReactNode, useState } from "react";

import type { Refusal } from "../../../api/refusal.tsx";
import { Button, TextField } from "../../../components/index.ts";
import { itemBankStrings } from "../../../locales/part-strings.ts";
import { isBlank } from "../question/words.ts";
import type { Contents } from "../listed.ts";
import type {
  Change,
  Draft,
  DraftItem,
  DraftSection,
  Place,
  Rules,
  SectionName,
} from "./draft.ts";
import { type Arrival, ItemsEditor } from "./items.tsx";
import { PlacedSetRow } from "./placed-set.tsx";
import { NO_MEMBERS, type RefusedMembers } from "./refused.ts";
import { SectionSettings } from "./section-settings.tsx";

/** The name of the field of the title of the section `index`, from 0. */
export function titleField(index: number): string {
  return `section-${String(index)}`;
}

/** Whether `section` states what a test of one section has for itself. */
function statesItsOwn(section: DraftSection): boolean {
  const { title, timeLimit, passScore, instructions } = section;
  return (
    (section.questionSet === undefined && title.trim() !== "") ||
    timeLimit.trim() !== "" ||
    passScore.trim() !== "" ||
    !isBlank(instructions)
  );
}

/** What a section shows and does. */
export interface SectionProps {
  readonly section: DraftSection;
  /** The rules that hold in it. */
  readonly rules: Rules;
  /** Its place among the sections of the test, from 0. */
  readonly index: number;
  /** Whether the test has other sections. */
  readonly isOfMany: boolean;
  /** When candidates read the explanations of the test. */
  readonly explanations: Draft["explanations"];
  /** What each section is called, in order. */
  readonly sectionNames: readonly SectionName[];
  readonly contents: Contents;
  /** The identifiers of the items the test takes. */
  readonly taken: ReadonlySet<string>;
  /** The members the last refusal names, by the key of what they are of. */
  readonly refused: RefusedMembers;
  readonly refusal: Refusal | undefined;
  /** The item last moved here with the form of an item, if one was. */
  readonly arrival: Arrival | undefined;
  readonly onChange: (change: Change) => void;
  readonly onFound: (items: readonly ListedContent[]) => void;
  /** Takes the items of the question set in the section `section`. */
  readonly onSetRead: (section: string, items: readonly string[]) => void;
  /** Moves an item, which the section it goes to then announces. */
  readonly onItemMoved: (item: DraftItem, name: string, to: Place) => void;
  /** Removes it from its place. */
  readonly onRemove: (section: DraftSection, index: number) => void;
}

/** A section. */
export const SectionEditor = memo(function SectionEditor({
  section,
  rules,
  index,
  isOfMany,
  explanations,
  sectionNames,
  contents,
  taken,
  refused,
  refusal,
  arrival,
  onChange,
  onFound,
  onSetRead,
  onItemMoved,
  onRemove,
}: SectionProps): ReactNode {
  const { assembly: words } = itemBankStrings.useStrings();
  const { questionSet: set } = section;
  const members = refused.get(section.key) ?? NO_MEMBERS;
  // What was asked once stays, and does not go while it is being cleared.
  const [wasAsked, setWasAsked] = useState(false);
  const isAsked = wasAsked || isOfMany || statesItsOwn(section);
  if (isAsked && !wasAsked) {
    setWasAsked(true);
  }
  const settings = (value: Partial<Omit<DraftSection, "key" | "items">>) => {
    onChange({ kind: "section", section: section.key, settings: value });
  };
  return (
    <div
      className="staff-section"
      {...(isOfMany
        ? { role: "region", "aria-label": sectionNames[index]?.name }
        : {})}
    >
      {isAsked && set === undefined ? (
        <div className="staff-form">
          <TextField
            label={words.sectionTitle}
            description={words.sectionTitleDescription}
            name={titleField(index)}
            autoComplete="off"
            isRequired={isOfMany}
            value={section.title}
            onChange={(title) => settings({ title })}
            {...(members.includes("title")
              ? { errorMessage: words.rules.title }
              : {})}
          />
        </div>
      ) : null}
      {set === undefined ? (
        <ItemsEditor
          sectionKey={section.key}
          items={section.items}
          level={isOfMany ? 4 : 3}
          index={index}
          sectionNames={sectionNames}
          contents={contents}
          taken={taken}
          refused={refused}
          refusedText={
            members.includes("items") ? words.rules.items : undefined
          }
          refusal={refusal}
          arrival={arrival}
          onChange={onChange}
          onFound={onFound}
          onItemMoved={onItemMoved}
        />
      ) : (
        <PlacedSetRow
          sectionKey={section.key}
          set={set}
          title={section.title}
          content={contents.get(set.id)}
          members={members}
          onRead={onSetRead}
          onChange={(questionSet) => settings({ questionSet })}
          onRemove={isOfMany ? undefined : () => onRemove(section, index)}
        />
      )}
      {set === undefined && section.items.length === 0 ? null : (
        <div>
          <SectionSettings
            section={section}
            rules={rules}
            index={index}
            isOfMany={isOfMany}
            isAsked={isAsked}
            explanations={explanations}
            members={members}
            refusal={refusal}
            onChange={settings}
          />
        </div>
      )}
      {isOfMany ? (
        <Button
          label={words.removeSectionNamed(sectionNames[index]?.name ?? "")}
          variant="text"
          onPress={() => onRemove(section, index)}
        >
          {words.removeSection}
        </Button>
      ) : null}
    </div>
  );
});
