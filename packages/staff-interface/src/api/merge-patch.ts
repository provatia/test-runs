/**
 * The merge patches (RFC 7396) with which the API is asked for a change, and
 * how a change stands to another of the same made meanwhile.
 */

import { asSeen } from "../language/entered-text.ts";

/** The members of a request, those that are `undefined` left out of it. */
export type Members = Readonly<Record<string, unknown>>;

/** Whether a merge changes `value` member by member. */
function isObject(value: unknown): value is Members {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Whether `one` and `other` hold the same JSON. */
export function isSame(one: unknown, other: unknown): boolean {
  return JSON.stringify(one) === JSON.stringify(other);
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
      .filter((name) => !isSame(before[name], after[name]))
      .map((name) => {
        const [was, is] = [before[name], after[name]];
        return [
          name,
          isObject(was) && isObject(is) ? mergePatch(was, is) : (is ?? null),
        ];
      }),
  );
}

/** `value` as the platform gives it back: a name as seen, a time cut short. */
function asGivenBack(value: unknown): unknown {
  return typeof value === "string"
    ? asSeen(value).replace(".000Z", "Z")
    : (value ?? null);
}

/**
 * Whether `held`, as the platform gives it, is as the merge of `patch` makes
 * it. The objects of a list name what each is of, and are the same in any
 * order, which the platform chooses; the order of anything else is a value.
 */
export function isMerged(held: unknown, patch: unknown): boolean {
  if (isObject(patch)) {
    const members: Members = isObject(held) ? held : {};
    return Object.entries(patch).every(
      ([name, given]) => given === undefined || isMerged(members[name], given),
    );
  }
  if (Array.isArray(patch)) {
    return (
      Array.isArray(held) &&
      held.length === patch.length &&
      patch.every((given, place) =>
        isObject(given)
          ? held.some((each) => isMerged(each, given))
          : isMerged(held[place], given),
      )
    );
  }
  return asGivenBack(held) === asGivenBack(patch);
}

/**
 * Whether what `patch` changes, and `made` did not, is in `now` as it was in
 * `before`.
 */
export function isUntouched(
  patch: unknown,
  made: unknown,
  before: unknown,
  now: unknown,
): boolean {
  if (!isObject(patch) || !isObject(made)) {
    return made !== undefined || isSame(before, now);
  }
  const [was, is] = [before, now].map((value) =>
    isObject(value) ? value : {},
  );
  return Object.entries(patch).every(
    ([name, given]) =>
      given === undefined ||
      isUntouched(given, made[name], was?.[name], is?.[name]),
  );
}

/** Whether `held`, as the platform gives it, is `given`, and nothing more. */
export function isStored(held: unknown, given: unknown): boolean {
  return isMerged(held, given) && isMerged(given, held);
}

/**
 * `value`, which was changed from `before`, with what `now` has changed of it
 * since: an object member by member, and anything else as `value` has it where
 * that was changed.
 */
export function rebased<Value>(value: Value, before: Value, now: Value): Value {
  if (!isObject(value) || !isObject(before) || !isObject(now)) {
    return isSame(value, before) ? now : value;
  }
  return Object.fromEntries(
    Object.keys({ ...now, ...value })
      .map((name) => [name, rebased(value[name], before[name], now[name])])
      .filter(([, member]) => member !== undefined),
  ) as Value;
}

/**
 * The JSON pointers, beneath `at`, of what both `value` and `now` have changed
 * of `before`, each to something else.
 */
export function disputed(
  value: unknown,
  before: unknown,
  now: unknown,
  at = "",
): readonly string[] {
  if (isSame(value, before) || isSame(now, before) || isStored(now, value)) {
    return [];
  }
  if (!isObject(value) || !isObject(now)) {
    return [at];
  }
  const was = isObject(before) ? before : {};
  return Object.keys({ ...now, ...value }).flatMap((name) =>
    disputed(value[name], was[name], now[name], `${at}/${name}`),
  );
}
