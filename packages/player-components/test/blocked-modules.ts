/** Modules that the browser does not load for a while, as without a connection. */
import { onTestFinished } from "vitest";
import { cdp } from "vitest/browser";

/**
 * Has the browser load no module whose path holds `path` until the returned
 * function is called or the test finishes.
 */
export async function withoutModule(
  path: string,
): Promise<() => Promise<unknown>> {
  const block = (urls: readonly string[]) =>
    cdp().send("Network.setBlockedURLs", { urls: [...urls] });
  await cdp().send("Network.enable");
  await block([`*${path}*`]);
  const unblock = () => block([]);
  onTestFinished(async () => {
    await unblock();
  });
  return unblock;
}
