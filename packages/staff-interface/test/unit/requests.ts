/**
 * Has the browser record every request of a test's page: by itself it records
 * the first 250, and a page asks for each module on its own, so that a test
 * would find no request that came later.
 */
performance.setResourceTimingBufferSize(10_000);
