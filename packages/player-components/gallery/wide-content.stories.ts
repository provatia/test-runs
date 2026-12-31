import type { Meta, StoryObj } from "@storybook/web-components-vite";

import { itemMarkup } from "../samples/items.ts";
import { ENGLISH } from "../src/locales/english.ts";
import { INDONESIAN } from "../src/locales/indonesian.ts";
import { bodyOf, onceUpdated } from "./support.ts";

/** What a story of wide content shows. */
interface Arguments {
  /** How many years the table has a column for. */
  readonly years: number;
  /** Whether its region has the focus. */
  readonly focused: boolean;
  /** Whether it says in Indonesian rather than English that there is more. */
  readonly indonesian: boolean;
  /** The direction of the page. */
  readonly direction: "ltr" | "rtl";
}

type Story = StoryObj<Arguments>;

/** Focuses the region of the table of `item`, once it was seen to be wide. */
function focusRegion(item: HTMLElement): void {
  const wide = bodyOf(item)?.querySelector("provatia-wide-content");
  const region = wide?.shadowRoot?.querySelector<HTMLElement>("[role]");
  if (region == null) {
    requestAnimationFrame(() => {
      focusRegion(item);
    });
  } else {
    region.focus();
  }
}

/** An item with the rain in two provinces in a table, a year to a column. */
function render(story: Arguments): HTMLElement {
  const rows = [
    ["Year", 2016],
    ["Aceh", 1840],
    ["Bali", 1712],
  ] as const;
  const item = document.createElement("provatia-item");
  item.base = location.origin;
  item.locale = story.indonesian ? INDONESIAN : ENGLISH;
  item.dir = story.direction;
  item.markup = itemMarkup(
    `<table><tbody>${rows
      .map(
        ([name, first]) =>
          `<tr><th>${name}</th>${Array.from(
            { length: story.years },
            (_, year) => `<td>${String(first + year)}</td>`,
          ).join("")}</tr>`,
      )
      .join("")}</tbody></table>`,
  );
  if (story.focused) {
    onceUpdated(item, () => {
      focusRegion(item);
    });
  }
  return item;
}

/**
 * `<provatia-wide-content>` holds a table, a `pre`, or a formula of the
 * content. Where that is wider than its column, it scrolls sideways in a
 * region of its own, by the keyboard too, and a line beneath it says so.
 */
const META: Meta<Arguments> = {
  title: "Content/Wide content",
  component: "provatia-wide-content",
  render,
  parameters: {
    absentStates: {
      disabled: "It holds content, which is always there to be read.",
      selected: "It offers nothing to select.",
      invalid: "It takes no value, so none is invalid.",
    },
  },
  args: { years: 24, focused: false, indonesian: false, direction: "ltr" },
};

export default META;

/** The table has more columns than there is room for. */
export const Default: Story = {};

/** The region has the focus, and the arrow keys scroll it. */
export const Focused: Story = { args: { focused: true } };

/** The table has room, and stands there as it is. */
export const WithRoom: Story = { args: { years: 3 } };

/** The line beneath the table in Indonesian. */
export const Indonesian: Story = { args: { indonesian: true } };

/** The page is written right to left, and begins at its right. */
export const RightToLeft: Story = { args: { direction: "rtl" } };
