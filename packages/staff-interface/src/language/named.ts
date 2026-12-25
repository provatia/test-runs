/** Names of a locale by the codes of the API, which may hold others. */

/** Whether `names` has a name for `code`. */
export function isNamed<Names extends object>(
  names: Names,
  code: PropertyKey,
): code is keyof Names {
  return Object.hasOwn(names, code);
}
