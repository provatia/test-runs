/**
 * What stays in place as a page scrolls: the areas at the foot of a phone, the
 * sum of what is done on a long page, what a division of candidates comes to,
 * and what a list refuses. How high each is depends on the rows that its words
 * take in the reader's size of text.
 */
import type { RefCallback } from "react";

/**
 * The reference that states the height of what it is given to as `property`, by
 * which the stylesheets keep the page, and what takes the focus, clear of it.
 */
export function measuredAs(
  property: `--staff-${"bar" | "foot" | "refusal" | "sum"}`,
): RefCallback<HTMLElement> {
  return (place) => {
    if (place === null) {
      return;
    }
    const { style } = document.documentElement;
    const measuring = new ResizeObserver(() => {
      const isInPlace = getComputedStyle(place).position !== "static";
      style.setProperty(property, `${isInPlace ? place.clientHeight : 0}px`);
    });
    measuring.observe(place);
    return () => {
      measuring.disconnect();
      style.removeProperty(property);
    };
  };
}
