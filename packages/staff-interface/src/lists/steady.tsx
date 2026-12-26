/**
 * Leaves out a press that was meant for what a finger was about to touch and
 * falls on what has just come there: a row that is added, a notice that
 * appears above, or a name that takes a second line moves what stands below,
 * a row that goes brings the next in its place, and a button that did what
 * it says may offer the opposite, so that the second tap of two would take
 * the first back or do the same to somebody else. A row that comes where
 * nothing was to be pressed took no press's place, and takes its first at
 * once.
 */
import {
  type MouseEvent,
  type ReactNode,
  type RefObject,
  useCallback,
  useLayoutEffect,
  useRef,
} from "react";

import { isMeant } from "../components/index.ts";

/** What is pressed as one: a row, or a button under the rows. */
const PRESSED = "li, button";

/** What opens over the page as it is asked for, and moves nothing of it. */
const OPENED = "[popover], dialog";

/** Where something stands in the page, as a box. */
interface Place {
  readonly top: number;
  readonly left: number;
  readonly bottom: number;
  readonly right: number;
}

/** Where something stands in the page, what it offers, and since when. */
interface Standing extends Place {
  /** What a button says. A row says the time left, which changes by itself. */
  readonly offered: string | null;
  readonly since: number;
}

/**
 * Where `element` stands in the page, wherever it is scrolled to and though
 * the screen still moves in as it arrives.
 */
function placeOf(element: Element): Place {
  let top = 0;
  let left = 0;
  let placed: Element | null = element;
  while (placed instanceof HTMLElement) {
    top += placed.offsetTop;
    left += placed.offsetLeft;
    placed = placed.offsetParent;
  }
  const { offsetHeight = 0, offsetWidth = 0 } =
    element instanceof HTMLElement ? element : {};
  return { top, left, bottom: top + offsetHeight, right: left + offsetWidth };
}

/** Whether `place` is seen: nothing in a popover that is closed has a size. */
function isSeen({ top, bottom }: Place): boolean {
  return bottom > top;
}

/** Whether `one` and `other` share any of the page. */
function overlap(one: Place, other: Place): boolean {
  return (
    one.top < other.bottom &&
    other.top < one.bottom &&
    one.left < other.right &&
    other.left < one.right
  );
}

/**
 * The reference to give a list, and what it does as a press comes to it. The
 * focus stays on a button that moves, so that a key pressed there is meant for
 * it, and `moveFocus` judges one where the screen gives the focus to another.
 */
export function useSteady<List extends HTMLElement>(): readonly [
  RefObject<List | null>,
  (press: MouseEvent) => void,
] {
  const list = useRef<List>(null);
  /** Undefined until the screen has shown the list, when nobody reaches for it. */
  const standings = useRef<ReadonlyMap<Element, Standing>>(undefined);

  const look = useCallback(() => {
    const now = Date.now();
    const earlier = standings.current;
    const { current: shown } = list;
    standings.current = new Map(
      [...(shown?.querySelectorAll(PRESSED) ?? [])]
        // The list may itself stand in what is opened.
        .filter((element) => element.closest(OPENED) === shown?.closest(OPENED))
        .map((element) => {
          const place = placeOf(element);
          const offered =
            element instanceof HTMLButtonElement ? element.textContent : null;
          const before = earlier?.get(element);
          if (
            before?.top === place.top &&
            before.left === place.left &&
            before.offered === offered
          ) {
            return [element, before] as const;
          }
          // Moved, changed, or come where something else could be pressed.
          const isInPlaceOfAnother =
            isSeen(place) &&
            ((before !== undefined && isSeen(before)) ||
              [...(earlier?.values() ?? [])].some((other) =>
                overlap(other, place),
              ));
          return [
            element,
            { ...place, offered, since: isInPlaceOfAnother ? now : 0 },
          ] as const;
        }),
    );
  }, []);

  // The page above the list is drawn again with it, and a row of the list may
  // grow by itself.
  useLayoutEffect(() => {
    look();
    const { current: shown } = list;
    if (shown === null) {
      return undefined;
    }
    const growing = new ResizeObserver(look);
    growing.observe(shown);
    return () => growing.disconnect();
  });

  const leaveOut = useCallback((press: MouseEvent) => {
    const pressed =
      press.target instanceof Element ? press.target.closest(PRESSED) : null;
    const standing =
      pressed === null ? undefined : standings.current?.get(pressed);
    if (!isMeant(press.nativeEvent, standing?.since ?? 0)) {
      press.preventDefault();
      press.stopPropagation();
    }
  }, []);
  return [list, leaveOut];
}

/** A section of a screen with a list whose rows are acted on at once. */
export function SteadySection({
  children,
}: {
  readonly children: ReactNode;
}): ReactNode {
  const [section, leaveOut] = useSteady<HTMLElement>();
  return (
    <section ref={section} className="staff-section" onClickCapture={leaveOut}>
      {children}
    </section>
  );
}
