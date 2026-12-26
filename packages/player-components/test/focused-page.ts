import { beforeAll, vi } from "vitest";

// A new page of Firefox may not have the focus yet, and then the first key
// pressed gives it that and does nothing else: Tab moved the focus nowhere in
// 14 of 60 new pages beside six busy processors.
beforeAll(async () => {
  await vi.waitUntil(() => {
    window.focus();
    return document.hasFocus();
  });
});
