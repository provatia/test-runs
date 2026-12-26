import type { PropertyValues } from "lit";

import type { ActiveSupports } from "../accessibility/active-supports.js";

/**
 * The grant of an asset URL of the kernel, the path segment after
 * `/v1/assets/`, which the kernel renews while the rest names the same file.
 */
export const ASSET_GRANT = /\/v1\/assets\/[^/"\s]+\//g;

/**
 * `text` with the grant of each asset URL of the kernel left out, by which a
 * host tells content that changed from content whose URLs were renewed.
 */
export function withoutGrants(text: string): string {
  return text.replaceAll(ASSET_GRANT, "/v1/assets/");
}

/**
 * Whether `value` and `old`, lists a host gives a component to show, differ:
 * the `hasChanged` of their properties, since each item view holds new lists
 * of the same content.
 */
export function isContentChanged(value: unknown, old: unknown): boolean {
  return JSON.stringify(value) !== JSON.stringify(old);
}

/** Whether `value` and `old` differ in the grants of asset URLs alone. */
function isRenewed(value: unknown, old: unknown): boolean {
  return (
    value !== undefined &&
    old !== undefined &&
    withoutGrants(JSON.stringify(value)) === withoutGrants(JSON.stringify(old))
  );
}

/**
 * What the update `changed` asks of a component, `host`, that shows the
 * content its properties `content` hold: to show it anew, `replaced`; to
 * keep what it shows, with the focus and what the candidate is doing in it,
 * and give its files their new URLs, `renewed`, as the kernel renews their
 * grant while an item is on screen; or nothing.
 */
export function contentChange<Content extends string>(
  host: Readonly<Record<Content, unknown>> & {
    readonly supports: ActiveSupports;
  },
  changed: PropertyValues,
  content: readonly Content[],
): "replaced" | "renewed" | undefined {
  const supports = changed.get("supports") as ActiveSupports | undefined;
  if (
    (changed.has("supports") &&
      supports?.document !== host.supports.document) ||
    ["itemKey", "base", "registry", "locale"].some((name) => changed.has(name))
  ) {
    return "replaced";
  }
  const given = content.filter((name) => changed.has(name));
  if (given.length === 0) {
    return undefined;
  }
  return given.every((name) => isRenewed(host[name], changed.get(name)))
    ? "renewed"
    : "replaced";
}

/**
 * Has the code that asks for files again do `task`, once it has loaded, which
 * the first showing of an item does without. Where it does not load, the next
 * time asks again.
 */
function withRenewal(
  task: (renewal: typeof import("./asset-renewal.js")) => void,
): void {
  import("./asset-renewal.js").then(task, () => undefined);
}

/**
 * Asks again for each image, audio, video, and text track of `root` that
 * failed to load.
 */
export function loadFilesAgain(root: ParentNode): void {
  withRenewal((renewal) => renewal.loadFilesAgain(root));
}

/**
 * Gives what `root` shows and has still to load the grant of the asset URLs
 * that `content`, newly given, holds.
 */
export function renewAssets(root: ParentNode, content: unknown): void {
  withRenewal((renewal) => renewal.renewAssets(root, content));
}
