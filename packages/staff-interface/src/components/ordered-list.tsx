/**
 * An ordered list of the staff interface whose order a staff member changes,
 * drawn as rows are: each entry is numbered, with what it shows, and an arrow
 * up and one down at its end, buttons named for the entry, or, where the
 * entries are forms, on the line of an entry's heading. A key and a pointer
 * press them alike. The focus stays on the button of the entry moved, and its
 * new place is announced. An entry that is alone has no buttons. The buttons
 * of an entry are rendered again only when its name or which of them move it
 * changes, since a list may have 1,000.
 */
import "./ordered-list.css";
import { DOWN, UP } from "@provatia/tokens/icons";
import { memo, type ReactNode, useLayoutEffect, useRef, useState } from "react";

import { Icon } from "./icon.tsx";
import { KeptRow, type RowsProps } from "./rows.tsx";
import { useStableCallback } from "./stable-callback.ts";
import { StepButton } from "./step-button.tsx";

/** Which way an entry is moved. */
type Direction = "up" | "down";

/** The properties of an ordered list of entries of type `Value`. */
export interface OrderedListProps<Value> {
  /** The accessible name of the list. */
  readonly label: string;
  /** The entries, in order. */
  readonly items: readonly Value[];
  /** The identifier of `item`, unique in the list. */
  readonly itemKey: (item: Value) => string;
  /** What `item` is called where its buttons and its new place name it. */
  readonly itemName: (item: Value) => string;
  /**
   * What the entry `item`, the entry `index` of the list from 0, shows:
   * its name first, which takes the room left, and then what is done with
   * it, such as a button that removes it.
   */
  readonly children: (item: Value, index: number) => ReactNode;
  /**
   * What heads the entry `item`, where each entry is a form, such as a
   * section of a test: its heading, which stands on one line with the
   * buttons that move it, the form below. Without it, each entry is one
   * line, numbered, its buttons at its end.
   */
  readonly heading?: (item: Value, index: number) => ReactNode;
  /** The accessible name of the button that moves the entry `name` up. */
  readonly moveUpLabel: (name: string) => string;
  /** The accessible name of the button that moves the entry `name` down. */
  readonly moveDownLabel: (name: string) => string;
  /** What is announced once the entry `name` is at `place`, from 1. */
  readonly movedText: (name: string, place: number) => string;
  /**
   * What is announced of another change of the entries, such as that one
   * was removed, when it changes.
   */
  readonly announcement?: string;
  /** What moving the entry `from` to the place `to`, each from 0, does. */
  readonly onMove: (from: number, to: number) => void;
}

/** The buttons that move the entry `itemKey`, called `name`. */
const Steps = memo(function Steps({
  itemKey,
  name,
  isFirst,
  isLast,
  moveUpLabel,
  moveDownLabel,
  onStep,
}: Pick<OrderedListProps<unknown>, "moveUpLabel" | "moveDownLabel"> & {
  readonly itemKey: string;
  readonly name: string;
  readonly isFirst: boolean;
  readonly isLast: boolean;
  readonly onStep: (itemKey: string, direction: Direction) => void;
}): ReactNode {
  return (
    <div className="provatia-row-actions">
      <span data-direction="up">
        <StepButton
          label={moveUpLabel(name)}
          onPress={
            isFirst
              ? undefined
              : () => {
                  onStep(itemKey, "up");
                }
          }
        >
          <Icon path={UP} />
        </StepButton>
      </span>
      <span data-direction="down">
        <StepButton
          label={moveDownLabel(name)}
          onPress={
            isLast
              ? undefined
              : () => {
                  onStep(itemKey, "down");
                }
          }
        >
          <Icon path={DOWN} />
        </StepButton>
      </span>
    </div>
  );
});

/** A list of rows whose order counts and stays: each stands after its number. */
export function OrderedRows<Value>({
  label,
  rows,
  rowKey,
  children,
}: Omit<RowsProps<Value>, "isAwaitingOthers">): ReactNode {
  return (
    <ol className="provatia-rows" aria-label={label} data-layout="lines">
      {rows.map((row) => (
        <KeptRow key={rowKey(row)} row={row} show={children} />
      ))}
    </ol>
  );
}

/** An ordered list. */
export function OrderedList<Value>({
  label,
  items,
  itemKey,
  itemName,
  children,
  heading,
  moveUpLabel,
  moveDownLabel,
  movedText,
  announcement = "",
  onMove,
}: OrderedListProps<Value>): ReactNode {
  const list = useRef<HTMLOListElement>(null);
  const moved = useRef<{ readonly to: number; readonly direction: Direction }>(
    undefined,
  );
  const [said, setSaid] = useState(announcement);
  const [announced, setAnnounced] = useState(announcement);
  if (announced !== announcement) {
    setAnnounced(announcement);
    setSaid(announcement);
  }

  // The browser takes the focus from an element that moves in the page, so
  // the button pressed is given it back once its entry is at its place.
  useLayoutEffect(() => {
    if (moved.current !== undefined) {
      const { to, direction } = moved.current;
      moved.current = undefined;
      list.current?.children[to]
        ?.querySelector<HTMLElement>(`[data-direction="${direction}"] button`)
        ?.focus();
    }
  });

  const step = useStableCallback((key: string, direction: Direction) => {
    const from = items.findIndex((item) => itemKey(item) === key);
    const item = items[from];
    if (item === undefined) {
      return;
    }
    const to = direction === "up" ? from - 1 : from + 1;
    moved.current = { to, direction };
    setSaid(movedText(itemName(item), to + 1));
    onMove(from, to);
  });

  return (
    <div className="provatia-ordered-list">
      <ol
        ref={list}
        className="provatia-rows"
        aria-label={label}
        data-layout={heading === undefined ? "lines" : "forms"}
      >
        {items.map((item, index) => {
          const key = itemKey(item);
          const steps =
            items.length === 1 ? null : (
              <Steps
                itemKey={key}
                name={itemName(item)}
                isFirst={index === 0}
                isLast={index === items.length - 1}
                moveUpLabel={moveUpLabel}
                moveDownLabel={moveDownLabel}
                onStep={step}
              />
            );
          const head = heading?.(item, index);
          return (
            <li key={key} className="provatia-row">
              <div className="provatia-row-body">
                {heading === undefined ? (
                  <>
                    <div className="provatia-row-text provatia-ordered-list-content">
                      {children(item, index)}
                    </div>
                    {steps}
                  </>
                ) : (
                  <>
                    {head == null && steps === null ? null : (
                      <div className="provatia-row-text">{head}</div>
                    )}
                    {steps}
                    <div className="provatia-ordered-list-form">
                      {children(item, index)}
                    </div>
                  </>
                )}
              </div>
            </li>
          );
        })}
      </ol>
      <span role="status" className="provatia-visually-hidden">
        {said}
      </span>
    </div>
  );
}
