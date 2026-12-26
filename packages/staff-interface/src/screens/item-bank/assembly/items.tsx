/**
 * The items of a section or a question set, in their order, and the adding of
 * others from the item bank.
 */
import type { ListedContent } from "@provatia/platform-client";
import { moveFocus } from "@provatia/tokens/presses";
import {
  memo,
  type ReactNode,
  useCallback,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import { type Refusal, RefusedGroup } from "../../../api/refusal.tsx";
import { Button, OrderedList } from "../../../components/index.ts";
import { Details } from "../../../forms/form.tsx";
import { useStrings } from "../../../locales/localization.tsx";
import { itemBankStrings } from "../../../locales/part-strings.ts";
import { useStableCallback } from "../../../stable-callback.ts";
import { useToast } from "../../../toast.tsx";
import { ItemPicker, type Taking } from "../picking/item-picker.tsx";
import type { Contents } from "../listed.ts";
import type {
  Change,
  DraftItem,
  DraftSection,
  Place,
  SectionName,
} from "./draft.ts";
import { ItemEntry } from "./item.tsx";
import { NO_MEMBERS, type RefusedMembers } from "./refused.ts";

/**
 * The items of a section from which one goes to a place by its number: the
 * buttons that move it by one would take long.
 */
const MANY = 10;

/**
 * What an item of an assembly is called: its title, once it is read, or
 * `deleted` where the item bank has it no more.
 */
function nameOf(
  { item }: DraftItem,
  contents: Contents,
  deleted: string,
): string {
  return contents.get(item)?.title ?? (contents.has(item) ? deleted : item);
}

/**
 * The points of `items` together, where the item bank says those of each: it
 * says them of the latest version alone.
 */
function pointsOf(
  items: readonly DraftItem[],
  contents: Contents,
): number | undefined {
  let sum = 0;
  for (const { item, version } of items) {
    const content = contents.get(item);
    if (
      content?.points === undefined ||
      (version !== undefined && version !== content.version)
    ) {
      return undefined;
    }
    sum += content.points;
  }
  return sum;
}

/** Where an item moved to from elsewhere is, and what is said of it. */
export interface Arrival {
  /** The place of the item in the section, from 0. */
  readonly place: number;
  readonly text: string;
}

/** What the items of a section show and do. */
export interface ItemsProps {
  /** The key of the section. */
  readonly sectionKey: string;
  readonly items: readonly DraftItem[];
  /** The level of the heading of the search for items. */
  readonly level: 3 | 4;
  /** Its place among the sections of the test, from 0. */
  readonly index: number;
  /** What each section is called, in order. */
  readonly sectionNames: readonly SectionName[];
  readonly contents: Contents;
  /** The identifiers of the items taken. */
  readonly taken: ReadonlySet<string>;
  /** The members the last refusal names, by the key of what they are of. */
  readonly refused: RefusedMembers;
  /** Why the list of items is refused, while it is. */
  readonly refusedText: string | undefined;
  readonly refusal: Refusal | undefined;
  /** The item last moved here with the form of an item, if one was. */
  readonly arrival: Arrival | undefined;
  readonly onChange: (change: Change) => void;
  readonly onFound: (items: readonly ListedContent[]) => void;
  /** Moves an item, which the section it goes to then announces. */
  readonly onItemMoved: (item: DraftItem, name: string, to: Place) => void;
}

/**
 * Moves the items of `sections`, called `sectionNames`, with the form of an
 * item, and says of the one last moved where it is, to the section it is in.
 */
export function useItemMoves(
  sections: readonly DraftSection[],
  sectionNames: readonly SectionName[],
  change: (made: Change) => void,
): {
  readonly arrivalIn: (section: string) => Arrival | undefined;
  readonly moveItem: ItemsProps["onItemMoved"];
} {
  const { assembly: words } = itemBankStrings.useStrings();
  const [last, setLast] = useState<{
    readonly section: string;
    readonly arrival: Arrival;
  }>();
  const moveItem = useStableCallback(
    (item: DraftItem, name: string, to: Place) => {
      const target = sections[to.section];
      if (target === undefined) {
        return;
      }
      const others = target.items.filter(({ key }) => key !== item.key);
      const place = Math.min(to.item, others.length);
      const section = sectionNames[to.section]?.name ?? "";
      change({ kind: "move item", item: item.key, to });
      setLast({
        section: target.key,
        arrival: {
          place,
          text: words.movedToSection(name, place + 1, section),
        },
      });
    },
  );
  return {
    arrivalIn: (section) =>
      last?.section === section ? last.arrival : undefined,
    moveItem,
  };
}

/**
 * The items of a section, in order, apart from the fields of the section,
 * so that typing in one shows none of up to 1,000 items again.
 */
const SectionItems = memo(function SectionItems({
  items,
  index,
  sectionNames,
  contents,
  refused,
  announcement,
  onChange,
  onItemMoved,
  onRemove,
}: Pick<
  ItemsProps,
  "index" | "sectionNames" | "contents" | "refused" | "onChange" | "onItemMoved"
> & {
  readonly items: readonly DraftItem[];
  readonly announcement: string;
  readonly onRemove: (item: DraftItem, name: string) => void;
}): ReactNode {
  const strings = useStrings();
  const { assembly: words } = itemBankStrings.useStrings();
  const shown = useRef({ items, index });
  useLayoutEffect(() => {
    shown.current = { items, index };
  }, [items, index]);
  const placeOf = useCallback(
    (item: DraftItem): Place => ({
      section: shown.current.index,
      item: shown.current.items.indexOf(item),
    }),
    [],
  );
  return (
    <OrderedList<DraftItem>
      label={words.itemsOf(sectionNames[index]?.name ?? "")}
      items={items}
      itemKey={(item) => item.key}
      itemName={(item) => nameOf(item, contents, words.deletedItem)}
      moveUpLabel={strings.order.moveUp}
      moveDownLabel={strings.order.moveDown}
      movedText={strings.order.movedTo}
      announcement={announcement}
      onMove={(from, to) => {
        const item = items[from];
        if (item !== undefined) {
          onChange({
            kind: "move item",
            item: item.key,
            to: { section: index, item: to },
          });
        }
      }}
    >
      {(item) => (
        <ItemEntry
          item={item}
          placeOf={placeOf}
          content={contents.get(item.item)}
          name={nameOf(item, contents, words.deletedItem)}
          sectionNames={sectionNames}
          isOfMany={items.length > MANY}
          members={refused.get(item.key) ?? NO_MEMBERS}
          onChange={onChange}
          onMoved={onItemMoved}
          onRemove={onRemove}
        />
      )}
    </OrderedList>
  );
});

/** The place of a button among those of an item, counted from the last. */
const REMOVE_BUTTON = -1;
const MOVE_BUTTON = -2;

/** The items of a section, and the search that adds to them. */
export function ItemsEditor({
  sectionKey,
  items,
  level,
  index,
  sectionNames,
  contents,
  taken,
  refused,
  refusedText,
  refusal,
  arrival,
  onChange,
  onFound,
  onItemMoved,
}: ItemsProps): ReactNode {
  const { assembly: words } = itemBankStrings.useStrings();
  const say = useToast();
  // A section without items is there for them to be added.
  const [isPicking, setIsPicking] = useState(items.length === 0);
  const [said, setSaid] = useState("");
  const shown = useRef<HTMLDivElement>(null);
  const focused = useRef<{ readonly place: number; readonly button: number }>(
    undefined,
  );
  const name = sectionNames[index]?.name ?? "";

  const [arrived, setArrived] = useState(arrival);
  if (arrived !== arrival) {
    setArrived(arrival);
    setSaid(arrival?.text ?? "");
  }
  useLayoutEffect(() => {
    if (arrival !== undefined) {
      focused.current = { place: arrival.place, button: MOVE_BUTTON };
    }
  }, [arrival]);

  // The button that removed an item went with it, and the one that moved
  // an item elsewhere went with the entry it was of: the focus goes to its
  // like, or to what adds items where none is left.
  useLayoutEffect(() => {
    if (focused.current !== undefined) {
      const { place, button } = focused.current;
      focused.current = undefined;
      const list = shown.current?.querySelector("details");
      if (list != null) {
        list.open = true;
      }
      const entry = [...(list?.querySelectorAll("li .staff-entry") ?? [])]
        .slice(0, place + 1)
        .at(-1);
      const next =
        entry === undefined
          ? shown.current?.querySelector<HTMLElement>("button, input")
          : [...entry.querySelectorAll("button")].at(button);
      moveFocus(() => next?.focus());
    }
  }, [items, arrival]);

  const takingOf = useCallback(
    ({ id }: ListedContent): Taking => ({
      press: "add",
      said: taken.has(id) ? words.isTaken : undefined,
    }),
    [taken, words],
  );
  const remove = useStableCallback((item: DraftItem, itemName: string) => {
    const at = items.indexOf(item);
    focused.current = { place: at, button: REMOVE_BUTTON };
    say(words.removed(itemName), () => {
      onChange({ kind: "return item", section: sectionKey, item, at });
    });
    onChange({ kind: "remove item", item: item.key });
  });

  return (
    <div ref={shown} className="staff-section">
      {refusedText === undefined ? null : (
        <RefusedGroup>{refusedText}</RefusedGroup>
      )}
      {items.length > 0 ? (
        <Details
          label={words.itemsHeld(items.length, pointsOf(items, contents))}
          refusal={refusal}
          isFilled
          layout="section"
        >
          <SectionItems
            items={items}
            index={index}
            sectionNames={sectionNames}
            contents={contents}
            refused={refused}
            announcement={said}
            onChange={onChange}
            onItemMoved={onItemMoved}
            onRemove={remove}
          />
        </Details>
      ) : refusedText === undefined && !isPicking ? (
        <p>{words.noItems}</p>
      ) : null}
      {items.length === 0 && isPicking ? null : (
        <Button
          label={isPicking ? words.stopAddingTo(name) : words.addItemsTo(name)}
          onPress={() => setIsPicking((before) => !before)}
        >
          {isPicking ? words.stopAdding : words.addItems}
        </Button>
      )}
      {isPicking ? (
        <ItemPicker
          label={words.pickerTitle(name)}
          level={level}
          taken={taken}
          takingOf={takingOf}
          onAdd={(found) => {
            onFound(found);
            onChange({
              kind: "add items",
              section: sectionKey,
              items: found.map(({ id }) => id),
            });
          }}
        />
      ) : null}
    </div>
  );
}
