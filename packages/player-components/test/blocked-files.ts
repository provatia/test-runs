/** Files that the browser does not load for a while, as without a connection. */
import { chromiumProtocol } from "@provatia/browser-testing/chromium-protocol";
import { onTestFinished } from "vitest";

/**
 * Has the browser load no file whose path holds `path` until the returned
 * function is called or the test finishes.
 */
export async function withoutFile(
  path: string,
): Promise<() => Promise<unknown>> {
  const block = (urls: readonly string[]) =>
    chromiumProtocol().send("Network.setBlockedURLs", { urls: [...urls] });
  await chromiumProtocol().send("Network.enable");
  await block([`*${path}*`]);
  const unblock = () => block([]);
  onTestFinished(async () => {
    await unblock();
  });
  return unblock;
}
