import type { Meta, StoryObj } from "@storybook/web-components-vite";

// The registry loads it with the first content that may be too wide.
import "../src/content/wide-content.ts";

import { adoptContentStyles } from "../src/content/content-styles.ts";
import { INDONESIAN } from "../src/locales/indonesian.ts";
import { focusOnceUpdated } from "./support.ts";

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

/** A table of the rain in two provinces, a year to a column. */
function render(story: Arguments): HTMLElement {
  const page = document.createElement("div");
  page.dir = story.direction;
  const root = page.attachShadow({ mode: "open" });
  adoptContentStyles(root, undefined);
  const wide = document.createElement("provatia-wide-content");
  wide.className = "provatia-grid";
  if (story.indonesian) {
    wide.locale = INDONESIAN;
  }
  const table = document.createElement("table");
  for (const [name, first] of [
    ["Year", 2016],
    ["Aceh", 1840],
    ["Bali", 1712],
  ] as const) {
    const row = table.insertRow();
    row.append(
      Object.assign(document.createElement("th"), { textContent: name }),
    );
    for (let year = 0; year < story.years; year += 1) {
      row.insertCell().textContent = String(first + year);
    }
  }
  wide.append(table);
  root.append(wide);
  if (story.focused) {
    focusOnceUpdated(wide, (shown) =>
      shown.shadowRoot?.querySelector<HTMLElement>("[role]"),
    );
  }
  return page;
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
