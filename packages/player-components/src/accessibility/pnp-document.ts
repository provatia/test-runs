import { declaredLanguage } from "./languages.js";

/**
 * The namespace of a document of the QTI 3 profile of AccessForAll PNP
 * 3.0, which its XSD declares as its target namespace.
 */
const PNP_NAMESPACE =
  "http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0";

/**
 * A candidate's PNP document, as the kernel returns it with the attempt. The
 * settings of a support are read from its element by the code that applies
 * them, which loads once the support is on.
 */
export interface PnpDocument {
  /**
   * The languages of the interface the document asks for, as BCP 47
   * language tags: the `xml:lang` of each `language-of-interface`, in the
   * document's order.
   */
  readonly interfaceLanguages: readonly string[];
  /**
   * The elements of the document by name, as `magnification`: each support
   * it assigns, the last of one that recurs, and each set of supports.
   */
  readonly elements: ReadonlyMap<string, Element>;
  /** The names of the supports the document's `prohibit-set` names. */
  readonly prohibited: ReadonlySet<string>;
}

/**
 * The number `text` writes, if it writes a finite one: an empty text,
 * which `Number` reads as 0, writes none.
 */
export function numberOf(text: string | null | undefined): number | undefined {
  const trimmed = text?.trim() ?? "";
  const value = trimmed === "" ? NaN : Number(trimmed);
  return Number.isFinite(value) ? value : undefined;
}

/**
 * The number above 0 `text` writes, if it writes one, for a setting that
 * leaves nothing to see or to hear at 0 or below.
 */
export function positiveOf(
  text: string | null | undefined,
): number | undefined {
  const value = numberOf(text);
  return value !== undefined && value > 0 ? value : undefined;
}

/** The text of the child of `element` named `name`, trimmed, if any. */
export function childText(
  element: Element | undefined,
  name: string,
): string | undefined {
  return [...(element?.children ?? [])]
    .find((child) => child.localName === name)
    ?.textContent.trim();
}

/**
 * Reads `text`, a PNP document as XML text; an attempt without a document,
 * whose `text` is `undefined`, has one that assigns nothing. The kernel
 * returns only a document it has read as valid.
 *
 * @example
 * ```ts
 * import { readPnpDocument } from "@provatia/player-components";
 *
 * const document = readPnpDocument(
 *   '<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><language-of-interface xml:lang="id"/></access-for-all-pnp>',
 * );
 * console.log(document.interfaceLanguages); // ["id"]
 * ```
 */
export function readPnpDocument(text: string | undefined): PnpDocument {
  const children =
    text === undefined
      ? []
      : [
          ...new DOMParser().parseFromString(text, "application/xml")
            .documentElement.children,
        ].filter((child) => child.namespaceURI === PNP_NAMESPACE);
  const elements = new Map(children.map((child) => [child.localName, child]));
  return {
    interfaceLanguages: children
      .filter((child) => child.localName === "language-of-interface")
      .map((child) => declaredLanguage(child) ?? "")
      .filter((language) => language !== ""),
    elements,
    prohibited: new Set(
      [...(elements.get("prohibit-set")?.children ?? [])].map(
        (support) => support.localName,
      ),
    ),
  };
}
