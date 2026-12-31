/**
 * What Safe Exam Browser's JavaScript API gives a page, sent with each
 * request to a service of another host than the page's, to which the
 * browser sends no headers of its own (`specs/kernel/safe-exam-browser`
 * "Hashes of Safe Exam Browser"). The developer page "Config Key" of Safe
 * Exam Browser, read on 2026-12-19, defines the API: each value is the
 * hash of a key for the address the page was loaded from.
 */

/**
 * The longest the hashes are awaited from the first byte of the page on, in
 * milliseconds.
 */
const LONGEST_WAIT_MILLISECONDS = 5000;

/** The part of the browser's JavaScript API read here. */
interface SafeExamBrowserApi {
  readonly security?: {
    readonly configKey?: string;
    readonly browserExamKey?: string;
  };
}

/**
 * The headers that carry what Safe Exam Browser's JavaScript API gives the
 * page: the hashes of its Config Key and of its Browser Exam Key, and the
 * address, without its fragment, the page was loaded from, for which the
 * browser computed them; none outside the browser.
 */
export async function safeExamBrowserHeaders(): Promise<
  Record<string, string>
> {
  const security = (globalThis as { SafeExamBrowser?: SafeExamBrowserApi })
    .SafeExamBrowser?.security;
  const [loaded] = performance.getEntriesByType(
    "navigation",
  ) as PerformanceResourceTiming[];
  // The browser for macOS gives empty strings as the scripts of the page
  // begin, and the hashes, both at once, some hundred milliseconds after it
  // began to receive the page (SEBAbstractModernWebView.swift of its version
  // 3.7.2). The clock of the page runs from the request for it on, which a
  // slow network leaves unanswered for seconds.
  const awaitedUntil = (loaded?.responseStart ?? 0) + LONGEST_WAIT_MILLISECONDS;
  while (security?.configKey === "" && performance.now() < awaitedUntil) {
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
  const { configKey, browserExamKey } = security ?? {};
  if (!configKey || !browserExamKey) {
    return {};
  }
  // The address of the document as it was loaded, which a later change of
  // the address bar, such as the removal of an access code from the
  // fragment, leaves as it was.
  return {
    "Safe-Exam-Browser-Page": (loaded?.name ?? location.href).replace(
      /#.*/,
      "",
    ),
    "Safe-Exam-Browser-Config-Key-Hash": configKey,
    "Safe-Exam-Browser-Request-Hash": browserExamKey,
  };
}
