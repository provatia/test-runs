import type { ResponseId } from "@provatia/kernel-client";

import type { Locale } from "../locales/locale.js";
import { loadFilesAgain } from "./content-changes.js";
import { adoptContentStyles } from "./content-styles.js";
import { contentStylesheets } from "./content-stylesheets.js";
import type { Registry, Rendering } from "./registry.js";
import type { ResponseDeclaration } from "./response-declaration.js";

/** What the content of an item or a test is rendered with. */
export interface ContentSetting {
  readonly registry: Registry;
  /** The kernel's base URL, against which asset URLs in content resolve. */
  readonly base: URL;
  /** The locale of the strings a component shows beside the content. */
  readonly locale: Locale;
  /** Whether media that would start by itself waits for the candidate. */
  readonly holdsMedia: boolean;
  /** Whether it is looked back on, and its media played back freely. */
  readonly isReviewed?: boolean;
  /** Hears of each thing the content in `host` waits for that does not load. */
  readonly unloaded: (error: unknown, host: HTMLElement) => void;
}

/** Content in a shadow root of its own, which its stylesheets alone style. */
export interface ContentPart {
  /** The element that holds it, to place where it is shown. */
  readonly host: HTMLElement;
  readonly root: ShadowRoot;
  /** What its renderers wait for. */
  readonly rendering: Rendering;
  /** Settles once each of its stylesheets has loaded or failed to. */
  readonly styled: Promise<void>;
}

/**
 * Shows `shown`, elements of a QTI document, in `host`, styled by the
 * stylesheets that each of `styling` declares, in that order.
 */
export function contentPart(
  host: HTMLElement,
  shown: readonly Element[],
  styling: readonly (Element | undefined)[],
  { registry, base, locale, holdsMedia, isReviewed, unloaded }: ContentSetting,
  declarations: ReadonlyMap<ResponseId, ResponseDeclaration> = new Map(),
): ContentPart {
  const rendering = registry.render(
    shown,
    base,
    declarations,
    locale,
    (error) => unloaded(error, host),
    holdsMedia,
    isReviewed,
  );
  const { links, applied } = contentStylesheets(styling, base);
  const root = host.attachShadow({ mode: "open" });
  adoptContentStyles(root, undefined);
  root.append(...links, rendering.content);
  return { host, root, rendering, styled: applied };
}

/** Asks again for what of `part` failed to load. */
export function loadPartAgain({ rendering, root }: ContentPart): void {
  rendering.loadAgain();
  loadFilesAgain(root);
}
