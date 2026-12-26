/**
 * What Safe Exam Browser's JavaScript API gives a page, sent with each
 * request to a service of another host than the page's, to which the
 * browser sends no headers of its own (`specs/kernel/safe-exam-browser`
 * "Hashes of Safe Exam Browser"). The developer page "Config Key" of Safe
 * Exam Browser, read on 2026-12-19, defines the API: each value is the
 * hash of a key for the address the page was loaded from.
 */

/** The part of the browser's JavaScript API read here. */
interface SafeExamBrowserApi {
  readonly security?: {
    readonly configKey?: unknown;
    readonly browserExamKey?: unknown;
  };
}

/**
 * The headers that carry what Safe Exam Browser's JavaScript API gives the
 * page: the hashes of its Config Key and of its Browser Exam Key, and the
 * address, without its fragment, the page was loaded from, for which the
 * browser computed them; none outside the browser.
 */
export function safeExamBrowserHeaders(): Record<string, string> {
  const security = (globalThis as { SafeExamBrowser?: SafeExamBrowserApi })
    .SafeExamBrowser?.security;
  const configKey = security?.configKey;
  const browserExamKey = security?.browserExamKey;
  if (typeof configKey !== "string" || typeof browserExamKey !== "string") {
    return {};
  }
  // The address of the document as it was loaded, which a later change of
  // the address bar, such as the removal of an access code from the
  // fragment, leaves as it was.
  const [loaded] = performance.getEntriesByType("navigation");
  const page = (loaded?.name ?? location.href).split("#")[0] ?? "";
  return {
    "Safe-Exam-Browser-Page": page,
    "Safe-Exam-Browser-Config-Key-Hash": configKey,
    "Safe-Exam-Browser-Request-Hash": browserExamKey,
  };
}
