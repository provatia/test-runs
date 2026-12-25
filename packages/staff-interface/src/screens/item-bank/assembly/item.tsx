/**
 * An item of a section of an assembly: its name, the version taken, its
 * removal, and its move to a place further away than the next.
 */
import type { ListedContent } from "@provatia/platform-client";
import { memo, type ReactNode, useLayoutEffect, useRef, useState } from "react";

import { Button, Select, TextField } from "../../../components/index.ts";
import { QuestionNote } from "../../../lists/question-note.tsx";
import { itemBankStrings } from "../../../locales/item-bank/strings.ts";
import { useStrings } from "../../../locales/localization.tsx";
import type { Change, DraftItem, Place, SectionName } from "./draft.ts";
import { WITHOUT_MAXIMUM } from "./refused.ts";
import { VersionSelect } from "./version.tsx";

/** The sections an item may go to, each by its place in the test. */
function optionsOf(sections: readonly SectionName[]): readonly {
  readonly value: string;
  readonly label: string;
}[] {
  return sections.flatMap(({ name, isQuestionSet }, index) =>
    isQuestionSet ? [] : [{ value: String(index), label: name }],
  );
}

/** The form that moves an item to a place of any section. */
function MoveForm({
  name,
  place,
  sectionNames,
  onMove,
  onCancel,
}: {
  readonly name: string;
  readonly place: Place;
  readonly sectionNames: readonly SectionName[];
  readonly onMove: (to: Place) => void;
  readonly onCancel: () => void;
}): ReactNode {
  const strings = useStrings();
  const { assembly: words } = itemBankStrings.useStrings();
  const form = useRef<HTMLFormElement>(null);
  /** The button that opened the form, which has the focus until then. */
  const opener = useRef<Element>(null);
  const [section, setSection] = useState(String(place.section));
  const options = optionsOf(sectionNames);
  const [number, setNumber] = useState(String(place.item + 1));
  useLayoutEffect(() => {
    opener.current ??= document.activeElement;
    form.current?.querySelector<HTMLElement>("select, input")?.focus();
  }, []);
  return (
    <form
      ref={form}
      className="staff-inline-form"
      aria-label={name}
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        const entered = Number(number);
        // A number past the end is the end, as a number before the first is
        // the first: the author sees where the item went.
        onMove({
          section: Number(section),
          item: Number.isInteger(entered) && entered > 0 ? entered - 1 : 0,
        });
      }}
    >
      {options.length === 1 ? null : (
        <Select<string>
          label={words.moveToSection}
          value={section}
          options={options}
          onChange={setSection}
        />
      )}
      <TextField
        label={words.moveToNumber}
        name="number"
        inputMode="numeric"
        autoComplete="off"
        value={number}
        onChange={setNumber}
      />
      <Button type="submit">{words.moveHere}</Button>
      <Button
        onPress={() => {
          onCancel();
          if (opener.current instanceof HTMLElement) {
            opener.current.focus();
          }
        }}
      >
        {strings.cancel}
      </Button>
    </form>
  );
}

/**
 * An item's version, its move elsewhere, and its removal. It is given no
 * place, which a change of another item may change, but the means to read it,
 * so that a change shows the items it changes again and no other.
 */
export const ItemEntry = memo(function ItemEntry({
  item,
  placeOf,
  content,
  name,
  sectionNames,
  isOfMany,
  members,
  onChange,
  onMoved,
  onRemove,
}: {
  readonly item: DraftItem;
  /** The place `item` has when this is called. */
  readonly placeOf: (item: DraftItem) => Place;
  readonly content: ListedContent | undefined;
  readonly name: string;
  readonly sectionNames: readonly SectionName[];
  /** Whether its section holds many items. */
  readonly isOfMany: boolean;
  /** The members of it that the last refusal names. */
  readonly members: readonly string[];
  readonly onChange: (change: Change) => void;
  readonly onMoved: (item: DraftItem, name: string, to: Place) => void;
  readonly onRemove: (item: DraftItem, name: string) => void;
}): ReactNode {
  const { assembly: words } = itemBankStrings.useStrings();
  /** The place the item had when the form that moves it was opened. */
  const [movedFrom, setMovedFrom] = useState<Place>();
  const move =
    optionsOf(sectionNames).length > 1
      ? words.toSection
      : isOfMany
        ? words.toNumber
        : "";
  return (
    <div className="staff-entry">
      <div className="staff-entry-name">
        <p>{name}</p>
        {content === undefined ? null : (
          <div className="provatia-row-note">
            <QuestionNote question={content} />
          </div>
        )}
      </div>
      <VersionSelect
        name={name}
        latest={content?.version}
        version={item.version}
        errorMessage={
          members.includes(WITHOUT_MAXIMUM)
            ? words.rules.itemWithoutMaximum
            : members.length > 0
              ? words.rules.item
              : undefined
        }
        onChange={(version) => {
          onChange({ kind: "item", item: item.key, settings: { version } });
        }}
      />
      {move === "" ? null : (
        <Button
          label={words.moveItem(move, name)}
          variant="text"
          onPress={() => {
            setMovedFrom(movedFrom === undefined ? placeOf(item) : undefined);
          }}
        >
          {move}
        </Button>
      )}
      <Button
        label={words.removeItem(name)}
        variant="text"
        onPress={() => {
          onRemove(item, name);
        }}
      >
        {words.remove}
      </Button>
      {movedFrom === undefined ? null : (
        <MoveForm
          name={name}
          place={movedFrom}
          sectionNames={sectionNames}
          onMove={(to) => {
            setMovedFrom(undefined);
            onMoved(item, name, to);
          }}
          onCancel={() => {
            setMovedFrom(undefined);
          }}
        />
      )}
    </div>
  );
});
