/**
 * Adding items of the item bank to a section of a test, assembled or of a
 * template, or to a question set: a search, and the items found, each
 * previewed over the screen, which stays as it is, and added by a button of
 * its own or all of those shown at once.
 */
import type {
  ContentDescription,
  ListedContent,
} from "@provatia/platform-client";
import { type ReactNode, useCallback, useState } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { Button, Modal } from "../../../components/index.ts";
import { ItemSearch } from "../../../lists/item-search.tsx";
import { itemBankStrings } from "../../../locales/part-strings.ts";
import { part, Parts } from "../../../navigation/parts.tsx";
import { useStableCallback } from "../../../stable-callback.ts";
import { hush } from "../../../toast.tsx";

/** The preview, which loads the player. */
const Preview = part(async () => (await import("../preview.tsx")).Preview);

/** What the row of an item found says, and what its button does. */
export interface Taking {
  /** What it says besides the item's kinds and its topic. */
  readonly said?: string | undefined;
  /** Adds the item, takes out the one chosen, or is not there. */
  readonly press: "add" | "remove" | "none";
}

/** The items of the item bank, which `onAdd` is given to add. */
export function ItemPicker({
  label,
  level,
  taken,
  takingOf,
  mostTogether = Number.POSITIVE_INFINITY,
  onAdd,
  onRemove,
}: {
  /** What the search is for. */
  readonly label: string;
  /**
   * The level of its heading, under that of its section; without it, `label`
   * is its accessible name alone.
   */
  readonly level?: 2 | 3 | 4 | 5;
  /** The identifiers of the items and the question sets the test holds. */
  readonly taken: ReadonlySet<string>;
  /** Of an item found; another function shows every row again. */
  readonly takingOf: (item: ListedContent) => Taking;
  /** How many items there is room for, more than which are not added at once. */
  readonly mostTogether?: number;
  readonly onAdd: (items: readonly ListedContent[]) => void;
  /** Takes out an item that `takingOf` has a button for. */
  readonly onRemove?: (item: ListedContent) => void;
}): ReactNode {
  const { assembly: words, itemBank } = itemBankStrings.useStrings();
  const [added, setAdded] = useState<readonly ListedContent[]>([]);
  const [previewed, setPreviewed] = useState<ListedContent>();
  const close = () => setPreviewed(undefined);
  const described = useLoaded<ContentDescription>(
    previewed &&
      `/v1/content/${previewed.id}/versions/${String(previewed.version)}/description`,
    { isAside: true },
  );
  const Heading = level && (`h${String(level)}` as "h2" | "h3" | "h4" | "h5");
  const add = useStableCallback((items: readonly ListedContent[]) => {
    onAdd(items);
    setAdded(items);
    // An offer to put back what was removed before would put it in twice.
    hush();
  });
  const remove = useStableCallback((item: ListedContent) => onRemove?.(item));
  const [first] = added;
  // What was removed since is said by what removed it.
  const said =
    first === undefined || added.some(({ id }) => !taken.has(id))
      ? ""
      : added.length === 1
        ? words.added(first.title)
        : words.addedTogether(added.length);
  const saidOf = useCallback(
    (item: ListedContent) => takingOf(item).said,
    [takingOf],
  );
  const actionsOf = useCallback(
    (item: ListedContent) => (
      <>
        <Button
          label={itemBank.previewTitle(item.title)}
          variant="text"
          onPress={() => setPreviewed(item)}
        >
          {itemBank.preview}
        </Button>
        {/* One button, which keeps the focus as it adds and takes out. */}
        {takingOf(item).press === "none" ? null : (
          <Button
            label={(takingOf(item).press === "add"
              ? words.addItem
              : words.removeItem)(item.title)}
            onPress={() => {
              if (takingOf(item).press === "add") {
                add([item]);
              } else {
                remove(item);
              }
            }}
          >
            {takingOf(item).press === "add" ? words.add : words.remove}
          </Button>
        )}
      </>
    ),
    [words, itemBank, takingOf, add, remove],
  );
  return (
    <div className="staff-section" role="group" aria-label={label}>
      {Heading === undefined ? null : <Heading>{label}</Heading>}
      <ItemSearch actionsOf={actionsOf} saidOf={saidOf}>
        {(found, isOfEarlierList) => {
          const free = found.filter((item) => takingOf(item).press === "add");
          return (
            <div className="staff-actions">
              {free.length < 2 || free.length > mostTogether ? null : (
                <Button
                  isDisabled={isOfEarlierList}
                  onPress={() => {
                    // The newest stands first here, and a test asks them in
                    // the order they were written in.
                    add(free.toReversed());
                  }}
                >
                  {words.addShown(free.length)}
                </Button>
              )}
              <span role="status">{said}</span>
            </div>
          );
        }}
      </ItemSearch>
      {previewed === undefined ? null : (
        <Modal title={itemBank.previewTitle(previewed.title)} onCancel={close}>
          <div className="provatia-dialog-actions">
            <Button onPress={close}>{words.closePreview}</Button>
          </div>
          <div className="staff-section staff-preview">
            <Parts>
              <Preview
                content={{ item: previewed.id, version: previewed.version }}
                declaresContext={
                  !described.isEarlier &&
                  described.value?.declares_context === true
                }
              />
            </Parts>
          </div>
        </Modal>
      )}
    </div>
  );
}
