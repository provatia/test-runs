import type { Supports } from "@provatia/kernel-client";

import type { PnpDocument } from "./pnp-document.js";

/**
 * A tool the player announces to the host page, which supplies it, as
 * `specs/player/accessibility` "Tools are supplied by the host" requires.
 */
export interface AnnouncedTool {
  /**
   * The tool's name, which names the slot of the complete player that
   * shows the host's element for it, `tool-<name>`: for an on-screen tool
   * of the PNP document, the name of its element without `-on-screen`, as
   * `calculator` or `dictionary`; for a companion material of the item,
   * `calculator`, `rule`, `protractor`, `digital-material`, or
   * `physical-material`.
   */
  readonly name: string;
  /**
   * The kind of calculator: the `calculator-type` the PNP document gives
   * `calculator-on-screen`, else the `qti-calculator-type` of the item's
   * `qti-calculator`, where either names one.
   */
  readonly calculatorType: string | undefined;
  /**
   * The elements of the item's `qti-companion-materials-info` that declare
   * the tool, each as XML text, in the item's order, from which a host
   * reads what the tool is to be, as a rule's increments or a digital
   * material's file; none for a tool the PNP document alone assigns.
   */
  readonly materials: readonly string[];
}

/** The suffix of the names of the on-screen tools of a PNP document. */
const ON_SCREEN = "-on-screen";

/**
 * The supports of a PNP document named as on-screen tools that the
 * components apply: the glossary, a support of catalog cards, whose content
 * the item renderer presents, and the notes on a highlight.
 */
const APPLIED_TOOLS: ReadonlySet<string> = new Set([
  "glossary-on-screen",
  "note-taking-on-screen",
]);

/**
 * The companion materials of the item `markup`, as the kernel presents it:
 * the children of its `qti-companion-materials-info`, but for extensions, of
 * other namespaces.
 */
function companionMaterials(markup: string): Element[] {
  const item = new DOMParser().parseFromString(
    markup,
    "application/xml",
  ).documentElement;
  return [...item.children]
    .filter((child) => child.localName === "qti-companion-materials-info")
    .flatMap((info) => [...info.children])
    .filter(({ namespaceURI }) => namespaceURI === item.namespaceURI);
}

/**
 * The tools to announce while the item `markup` is shown, or while no item
 * is, where `markup` is `undefined`: the on-screen tools `supports` lists as
 * active or offered, with the settings of `document`, and then the tools the
 * item's companion materials declare. A tool that
 * both name is announced once, the calculator with the PNP document's type
 * over the item's.
 *
 * @example
 * ```ts
 * import { announcedTools, initialSupports } from "@provatia/player-components";
 *
 * const supports = {
 *   active: ["calculator-on-screen"],
 *   offered: ["dictionary-on-screen"],
 *   prohibited: [],
 * };
 * const { document } = initialSupports(
 *   supports,
 *   '<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><calculator-on-screen calculator-type="scientific"/></access-for-all-pnp>',
 * );
 * const tools = announcedTools(supports, document, undefined);
 * console.log(tools.map((tool) => [tool.name, tool.calculatorType]));
 * // [["calculator", "scientific"], ["dictionary", undefined]]
 * ```
 */
export function announcedTools(
  supports: Supports,
  document: PnpDocument,
  markup: string | undefined,
): AnnouncedTool[] {
  const tools = new Map<string, AnnouncedTool>();
  for (const support of [...supports.active, ...supports.offered]) {
    if (support.endsWith(ON_SCREEN) && !APPLIED_TOOLS.has(support)) {
      const name = support.slice(0, -ON_SCREEN.length);
      tools.set(name, {
        name,
        calculatorType:
          name === "calculator"
            ? (document.elements
                .get(support)
                ?.getAttribute("calculator-type") ?? undefined)
            : undefined,
        materials: [],
      });
    }
  }
  for (const material of markup === undefined
    ? []
    : companionMaterials(markup)) {
    // `calculator` for a `qti-calculator`, and so for each.
    const name = material.localName.slice("qti-".length);
    const assigned = tools.get(name);
    const type = [...material.children]
      .find((child) => child.localName === "qti-calculator-type")
      ?.textContent.trim();
    tools.set(name, {
      name,
      calculatorType: assigned?.calculatorType ?? type,
      materials: [
        ...(assigned?.materials ?? []),
        new XMLSerializer().serializeToString(material),
      ],
    });
  }
  return [...tools.values()];
}
