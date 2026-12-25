/** The merge patches (RFC 7396) with which the API is asked for a change. */

/** The members of a request, those that are `undefined` left out of it. */
export type Members = Readonly<Record<string, unknown>>;

/** Whether a merge changes `value` member by member. */
function isObject(value: unknown): value is object {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/**
 * What makes `held` into `given`: the members that differ, one that is gone
 * as `null`. An object within is changed member by member, since a merge
 * keeps what its patch does not name.
 */
export function mergePatch(held: object, given: object): Members {
  const before: Members = { ...held };
  const after: Members = { ...given };
  return Object.fromEntries(
    Object.keys({ ...before, ...after })
      .filter(
        (name) => JSON.stringify(before[name]) !== JSON.stringify(after[name]),
      )
      .map((name) => {
        const [was, is] = [before[name], after[name]];
        return [
          name,
          isObject(was) && isObject(is) ? mergePatch(was, is) : (is ?? null),
        ];
      }),
  );
}
