/**
 * Adding items of the item bank to a section of a test, assembled or of a
 * template, or to a question set: a search, and the items found, each
 * previewed over the screen, which stays as it is, and added by a button of
 * its own or all of those shown at once.
 */
import type { ListedContent } from "@provatia/platform-client";
import { type ReactNode, useCallback, useState } from "react";

import { Button, Modal } from "../../../components/index.ts";
import { ItemSearch } from "../../../lists/item-search.tsx";
import { useLanguage } from "../../../locales/localization.tsx";
import { itemBankStrings } from "../../../locales/part-strings.ts";
import {
  part,
  Parts,
  reloadPage,
  Unavailable,
} from "../../../navigation/parts.tsx";
import { useStableCallback } from "../../../stable-callback.ts";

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
  /** Of an item found; another function shows every row again. */
  readonly takingOf: (item: ListedContent) => Taking;
  /** How many items there is room for, more than which are not added at once. */
  readonly mostTogether?: number;
  readonly onAdd: (items: readonly ListedContent[]) => void;
  /** Takes out an item that `takingOf` has a button for. */
  readonly onRemove?: (item: ListedContent) => void;
}): ReactNode {
  const { assembly: words, itemBank } = itemBankStrings.useStrings();
  const language = useLanguage();
  const [said, setSaid] = useState("");
  const [previewed, setPreviewed] = useState<ListedContent>();
  const close = () => setPreviewed(undefined);
  const Heading = level && (`h${String(level)}` as "h2" | "h3" | "h4" | "h5");
  const add = useStableCallback((items: readonly ListedContent[]) => {
    onAdd(items);
    setSaid(
      items.length === 1
        ? words.added(items[0]?.title ?? "")
        : words.addedTogether(items.length),
    );
  });
  const remove = useStableCallback((item: ListedContent) => {
    onRemove?.(item);
    setSaid(words.removed(item.title));
  });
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
            <Parts
              failed={<Unavailable language={language} onRetry={reloadPage} />}
            >
              <Preview
                content={{ item: previewed.id, version: previewed.version }}
              />
            </Parts>
          </div>
        </Modal>
      )}
    </div>
  );
}
