import type { QtiValue } from "@provatia/kernel-client";

import type { BaseType, Cardinality } from "../item/response-declaration.js";

/**
 * The single values of `response` of the base type `baseType`, in order:
 * its one value, the values of its container, or none for NULL or another
 * base type.
 */
export function valuesOf(
  response: QtiValue | undefined,
  baseType: BaseType,
): readonly unknown[] {
  if (response === undefined) {
    return [];
  }
  if ("base" in response) {
    const value = response.base?.[baseType];
    return value === undefined ? [] : [value];
  }
  if ("list" in response) {
    return response.list?.[baseType] ?? [];
  }
  return [];
}

/**
 * The response of `cardinality` holding `values` of the base type
 * `baseType`: one value, or NULL for none, when single; a container of
 * them, or NULL for none, otherwise.
 */
export function responseOf(
  values: readonly unknown[],
  baseType: BaseType,
  cardinality: Cardinality,
): QtiValue {
  if (cardinality === "single") {
    const [value] = values;
    return { base: value === undefined ? null : { [baseType]: value } };
  }
  return { list: values.length === 0 ? null : { [baseType]: [...values] } };
}

/**
 * What `record` holds for `name`, which content chooses: a response may be
 * named `constructor`, which every object inherits.
 */
export function heldFor<Value>(
  record: Readonly<Record<string, Value>>,
  name: string,
): Value | undefined {
  return Object.hasOwn(record, name) ? record[name] : undefined;
}

/** Whether `value` is NULL, whatever its cardinality. */
export function isNull(value: QtiValue): boolean {
  return Object.values(value)[0] == null;
}

/**
 * Whether `first` and `second` hold the same, as two readings of one JSON
 * document do.
 */
export function isSame(first: unknown, second: unknown): boolean {
  if (
    typeof first !== "object" ||
    typeof second !== "object" ||
    first === null ||
    second === null
  ) {
    return first === second;
  }
  const members = Object.entries(first);
  return (
    Array.isArray(first) === Array.isArray(second) &&
    members.length === Object.keys(second).length &&
    members.every(([name, member]) =>
      isSame(member, (second as Record<string, unknown>)[name]),
    )
  );
}
