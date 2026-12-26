/**
 * An item renderer placed in the page showing an item with one portable
 * custom interaction, whose modules the kernel's stand-in serves.
 */
import type { ItemView } from "@provatia/kernel-client";
// The host loads the stylesheet of the tokens, which sizes the components.
import "@provatia/tokens/tokens.css";

import type { ProvatiaItem } from "../../src/index.ts";
import { bodyRoot, placeInPage } from "../placed-item.ts";
import { ASSETS_PATH, KERNEL_ORIGIN } from "./origins.ts";

/** What the item view gives a portable custom interaction. */
export type PortableInteraction =
  ItemView["portable_custom_interactions"][number];

/** The locations the item view gives a module. */
type ModuleUrls = PortableInteraction["modules"][string];

/** A test module of the package `content/portable/`, by its name. */
export type TestModule = "api" | "forbidden";

/** The type identifier each test module registers its interaction under. */
const TYPE_IDENTIFIERS: Readonly<Record<TestModule, string>> = {
  api: "urn:fdc:provatia.com:2026:pci:api",
  forbidden: "urn:fdc:provatia.com:2026:pci:forbidden",
};

/**
 * The markup of an item whose portable custom interaction, bound to the
 * string response `RESPONSE`, runs the test module `module`, with the
 * `data-` attributes `attributes` and the interaction markup `markup`.
 */
export function itemMarkup(
  module: TestModule,
  attributes = "",
  markup = "",
): string {
  return `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="portable" title="Portable" time-dependent="false">
    <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
    <qti-item-body>
      <qti-portable-custom-interaction response-identifier="RESPONSE" module="${module}"
          custom-interaction-type-identifier="${TYPE_IDENTIFIERS[module]}" ${attributes}>
        <qti-interaction-markup>${markup}</qti-interaction-markup>
      </qti-portable-custom-interaction>
    </qti-item-body>
  </qti-assessment-item>`;
}

/**
 * A location of a module as the item view gives it: the asset URL `url`,
 * waited for `waitSeconds`, 7 unless another is given, as a location of a
 * module resolution file that states no wait is.
 */
export function moduleUrl(
  url: string,
  waitSeconds = 7,
): ModuleUrls["primary"] & object {
  return { url, wait_seconds: waitSeconds };
}

/**
 * What the item view gives the interaction of {@link itemMarkup} that runs
 * `module`, loaded from the file `modules/<module>.js` of the package
 * unless `portable` gives other modules.
 */
export function portableInteraction(
  module: TestModule,
  portable: Partial<PortableInteraction> = {},
): PortableInteraction {
  return {
    response_identifier: "RESPONSE",
    properties: {},
    template_variables: {},
    context_variables: {},
    modules: {
      [module]: { primary: moduleUrl(`${ASSETS_PATH}modules/${module}.js`) },
    },
    ...portable,
  };
}

/**
 * Places an item renderer showing `markup` with what the item view gives
 * its portable custom interaction, `portable`, against the kernel's
 * stand-in, and removes it once the test finishes.
 */
export function placePortableItem(
  markup: string,
  portable: PortableInteraction,
): ProvatiaItem {
  const item = document.createElement("provatia-item");
  item.base = KERNEL_ORIGIN;
  item.markup = markup;
  item.portableCustomInteractions = [portable];
  placeInPage(item);
  return item;
}

/**
 * The frame the item renderer `item` shows its portable custom interaction
 * in; throws where it shows none.
 */
export function frameOf(item: HTMLElement): HTMLIFrameElement {
  const frame = bodyRoot(item)
    .querySelector("provatia-portable-custom-interaction")
    ?.shadowRoot?.querySelector("iframe");
  if (frame === null || frame === undefined) {
    throw new Error("the item renderer shows no frame");
  }
  return frame;
}
