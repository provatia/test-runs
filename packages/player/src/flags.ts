import type { AttemptId, ItemKey } from "@provatia/attempt-controller";

/** The key under which the device keeps the flags of `attempt`. */
function keyOf(attempt: AttemptId): string {
  return `provatia-flags:${attempt}`;
}

/**
 * The questions of `attempt` that the candidate flagged on this device. What
 * cannot be read, as on a device that keeps nothing for the page, is no flag.
 */
export function loadFlags(attempt: AttemptId): readonly ItemKey[] {
  try {
    const stored: unknown = JSON.parse(
      localStorage.getItem(keyOf(attempt)) ?? "[]",
    );
    return Array.isArray(stored)
      ? stored.filter((item): item is ItemKey => typeof item === "string")
      : [];
  } catch {
    return [];
  }
}

/**
 * Keeps `flags` for `attempt` on this device, or nothing where there is none.
 * On a device that keeps nothing for the page, they last as long as the page.
 */
export function storeFlags(
  attempt: AttemptId,
  flags: readonly ItemKey[],
): void {
  try {
    if (flags.length === 0) {
      localStorage.removeItem(keyOf(attempt));
    } else {
      localStorage.setItem(keyOf(attempt), JSON.stringify(flags));
    }
  } catch {
    // The page keeps them, and no answer depends on them.
  }
}
