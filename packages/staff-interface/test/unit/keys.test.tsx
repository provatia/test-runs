import type { ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, expect, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";

import { useKeys, useKeysSetting } from "../../src/keys.ts";
import { showScreen } from "../support.tsx";

/** A screen whose key 4 calls `onPress`, with what takes keys itself. */
function Screen({ onPress }: { readonly onPress: () => void }): ReactNode {
  const [, setIsOn] = useKeysSetting();
  const isOn = useKeys((key) => {
    const isFour = key === "4";
    if (isFour) {
      onPress();
    }
    return isFour;
  });
  return (
    <>
      <p>{isOn ? "on" : "off"}</p>
      <input aria-label="Comment" />
      <textarea aria-label="Answer" readOnly value="Rust." />
      <button
        type="button"
        onClick={() => {
          setIsOn(!isOn);
        }}
      >
        Turn
      </button>
    </>
  );
}

/** The element `selector` finds on the screen. */
function shown(selector: string): HTMLElement {
  const element = document.querySelector<HTMLElement>(selector);
  if (element === null) {
    throw new Error(`the screen has no ${selector}`);
  }
  return element;
}

afterEach(() => {
  localStorage.clear();
});

test("a key acts where no text is typed, over an answer that is read too", async () => {
  const onPress = vi.fn();
  showScreen(<Screen onPress={onPress} />);
  await userEvent.keyboard("4");
  expect(onPress).toHaveBeenCalledTimes(1);
  shown("textarea").focus();
  await userEvent.keyboard("4");
  expect(onPress).toHaveBeenCalledTimes(2);

  shown("input").focus();
  await userEvent.keyboard("4");
  expect(onPress).toHaveBeenCalledTimes(2);
  shown("input").blur();
  await userEvent.keyboard("{Control>}4{/Control}");
  expect(onPress).toHaveBeenCalledTimes(2);
});

test("the keys stay off in this browser once they are turned off", async () => {
  const onPress = vi.fn();
  showScreen(<Screen onPress={onPress} />);
  await userEvent.click(shown("button"));
  expect(shown("p").textContent).toBe("off");
  await userEvent.keyboard("4");
  expect(onPress).not.toHaveBeenCalled();
  expect(localStorage.length).toBe(1);
});

test("a key acts as soon as the screen shows it", async () => {
  const onPress = vi.fn();
  const observer = new MutationObserver(() => {
    if (document.querySelector("p")?.textContent === "on") {
      observer.disconnect();
      document.body.dispatchEvent(
        new KeyboardEvent("keydown", { key: "4", bubbles: true }),
      );
    }
  });
  observer.observe(document, { childList: true, subtree: true });

  // Rendered as the application is, not at once as `showScreen` does.
  const host = document.body.appendChild(document.createElement("div"));
  const root = createRoot(host);
  onTestFinished(() => {
    root.unmount();
    host.remove();
  });
  root.render(<Screen onPress={onPress} />);

  await expect.poll(() => document.querySelector("p")?.textContent).toBe("on");
  expect(onPress).toHaveBeenCalledOnce();
});
