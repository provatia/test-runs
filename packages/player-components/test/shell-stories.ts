import type { Meta } from "@storybook/web-components-vite";
import { vi } from "vitest";

import "../src/index.ts";
import { LocalizedElement } from "../src/localized-element.ts";
import { placeInPage } from "./placed-item.ts";

/** What a story differs in from the others of its component. */
interface Story {
  readonly args?: object;
}

/** The stories of one component, with what they have in common. */
interface Stories {
  readonly [name: string]: Story;
  readonly default: Meta & { readonly render: (args: object) => HTMLElement };
}

/**
 * Places `shown` as {@link placeInPage} does, with the margin that the gallery
 * gives it, and waits for all that it shows.
 */
async function place(shown: HTMLElement): Promise<HTMLElement> {
  shown.style.margin = "var(--provatia-semantic-space-inset-region)";
  placeInPage(shown);
  const components = [shown, ...shown.querySelectorAll("*")].filter(
    (element) => element instanceof LocalizedElement,
  );
  const updates = () =>
    Promise.all(components.map(({ updateComplete }) => updateComplete));
  await updates();
  // Such as the list of questions, which a story opens.
  await vi.dynamicImportSettled();
  await updates();
  return shown;
}

/** Every story of the shell in the gallery: its name, and what shows it. */
export const SHELL_STORIES = Object.values(
  import.meta.glob<Stories>("../gallery/*.stories.ts", { eager: true }),
).flatMap(({ default: { title = "", args, render }, ...stories }) =>
  title.startsWith("Shell/")
    ? Object.entries(stories).map(([name, story]) => ({
        name: `${title} ${name}`,
        show: () => place(render({ ...args, ...story.args })),
      }))
    : [],
);
