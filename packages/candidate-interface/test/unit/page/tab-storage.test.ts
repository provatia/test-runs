import { expect, onTestFinished, test, vi } from "vitest";

import { chosenLanguage, keepLanguage } from "../../../src/page/language.ts";
import { tabStorage } from "../../../src/page/tab-storage.ts";

test("in a browser that refuses storage, the page keeps the entry token and the language apart", () => {
  const refused = vi.spyOn(globalThis, "sessionStorage", "get");
  onTestFinished(() => refused.mockRestore());
  refused.mockImplementation(() => {
    throw new DOMException("denied", "SecurityError");
  });
  const storage = tabStorage();
  storage.setItem("token", "ent_secret");
  keepLanguage(storage, "id");
  expect(storage.getItem("token")).toBe("ent_secret");
  expect(chosenLanguage(storage, ["en"])).toBe("id");
  storage.removeItem("token");
  expect(storage.getItem("token")).toBeNull();
  expect(chosenLanguage(storage, ["en"])).toBe("id");
});
