import { isolated } from "./content-document.js";
import { contentStylesheets } from "./content-stylesheets.js";
import type { Locale } from "../locales/locale.js";
import type { Registry } from "./registry.js";

/** One feedback of an item or a test, as it is shown. */
export interface FeedbackSection {
  /** The element that holds it, to place where it is shown. */
  readonly host: HTMLElement;
  /** The root of its content. */
  readonly root: ShadowRoot;
  /** The heading that shows its title, when it has one. */
  readonly heading: HTMLElement | undefined;
  /** Whether it says one paragraph of words, and nothing with a structure. */
  readonly isParagraph: boolean;
  /** Settles once each of its stylesheets has loaded or failed to. */
  readonly styled: Promise<void>;
  /** Settles once the modules it waits for have loaded, or one fails to. */
  readonly loaded: Promise<void>;
}

/**
 * `feedback`, a `qti-modal-feedback` or a `qti-test-feedback` element, rendered
 * by `registry` with `base` for its URLs and `locale` for the strings its
 * components show: a section of its `title`, when it has one, as a heading, and
 * its content, in a shadow root of its own. The stylesheets of `item`, which
 * holds a modal feedback, style it, and after them those it declares itself,
 * which style nothing else.
 */
export function feedbackSection(
  feedback: Element,
  registry: Registry,
  base: URL,
  locale: Locale,
  item?: Element,
): FeedbackSection {
  const section = document.createElement("section");
  section.className = feedback.localName;
  const title = feedback.getAttribute("title");
  const heading = title === null ? undefined : document.createElement("h2");
  if (heading !== undefined) {
    heading.textContent = title;
    section.append(heading);
  }
  const { content, loaded } = registry.render(
    feedback.childNodes,
    base,
    new Map(),
    locale,
  );
  const isParagraph =
    content.childElementCount === 1 &&
    content.querySelector("p:not(:has(*))") !== null;
  section.append(content);
  const stylesheets = contentStylesheets([item, feedback], base);
  const host = document.createElement("div");
  return {
    host,
    root: isolated(host, stylesheets.links, section),
    heading,
    isParagraph,
    styled: stylesheets.applied,
    loaded,
  };
}
