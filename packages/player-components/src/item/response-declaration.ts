import type { ResponseId } from "@provatia/kernel-client";

import { InvalidItemMarkupError } from "../errors.js";

/** The cardinalities QTI defines. */
const CARDINALITIES = ["single", "multiple", "ordered", "record"] as const;

/** The base types QTI defines. */
const BASE_TYPES = [
  "boolean",
  "directedPair",
  "duration",
  "file",
  "float",
  "identifier",
  "integer",
  "pair",
  "point",
  "string",
  "uri",
] as const;

/**
 * The cardinality of a response: how many values it holds, and how.
 */
export type Cardinality = (typeof CARDINALITIES)[number];

/**
 * The type of the values of a response, as the QTI 3.0.1 XSD enumerates
 * the values of the `base-type` attribute.
 */
export type BaseType = (typeof BASE_TYPES)[number];

/**
 * A response the item declares.
 */
export interface ResponseDeclaration {
  readonly identifier: ResponseId;
  readonly cardinality: Cardinality;
  /** Its base type, unless its cardinality is `record`. */
  readonly baseType: BaseType | undefined;
}

/** The value of `declaration`'s attribute `name`, which is one of `known`. */
function enumerated<T extends string>(
  declaration: Element,
  name: string,
  known: readonly T[],
): T | undefined {
  const declared = declaration.getAttribute(name);
  if (declared === null) {
    return undefined;
  }
  const value = known.find((candidate) => candidate === declared);
  if (value === undefined) {
    throw new InvalidItemMarkupError(
      `the response declaration ${declaration.getAttribute("identifier") ?? ""} declares the ${name} ${declared}, which QTI does not define`,
    );
  }
  return value;
}

/**
 * The responses the `qti-assessment-item` element `item` declares, by
 * identifier. Throws an {@link InvalidItemMarkupError} for a cardinality or
 * base type QTI does not define.
 */
export function responseDeclarations(
  item: Element,
): Map<ResponseId, ResponseDeclaration> {
  return new Map(
    [...item.children]
      .filter((child) => child.localName === "qti-response-declaration")
      .map((declaration) => {
        const identifier = (declaration.getAttribute("identifier") ??
          "") as ResponseId;
        const cardinality = enumerated(
          declaration,
          "cardinality",
          CARDINALITIES,
        );
        if (cardinality === undefined) {
          throw new InvalidItemMarkupError(
            `the response declaration ${identifier} declares no cardinality`,
          );
        }
        return [
          identifier,
          {
            identifier,
            cardinality,
            baseType: enumerated(declaration, "base-type", BASE_TYPES),
          },
        ];
      }),
  );
}
