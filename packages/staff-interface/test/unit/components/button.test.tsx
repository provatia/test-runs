import "@provatia/tokens/tokens.css";
import { expect, onTestFinished, test } from "vitest";
import { cdp, page } from "vitest/browser";

import "../../../src/components/components.css";
import { Button } from "../../../src/components/index.ts";
import { buttonOf, showScreen } from "../../support.tsx";

/** Whether the browser would press the button after Enter goes down on it. */
function isPressedBy(button: HTMLElement, repeat: boolean): boolean {
  return button.dispatchEvent(
    new KeyboardEvent("keydown", {
      key: "Enter",
      repeat,
      bubbles: true,
      cancelable: true,
    }),
  );
}

test("a button is pressed once by an Enter that is held, also one the focus has come to meanwhile", () => {
  const { host } = showScreen(<Button>Admit</Button>);
  const button = buttonOf(host, "Admit");
  expect(isPressedBy(button, false)).toBe(true);
  expect(isPressedBy(button, true)).toBe(false);
});

/** The relative luminance of a colour, as WCAG 2.2 defines it. */
function luminance(channels: readonly number[]): number {
  const [red = 0, green = 0, blue = 0] = channels.map((channel) => {
    const part = channel / 255;
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

/** The contrast on the screen of the words of `element` with what is behind. */
async function contrastOfWords(element: HTMLElement): Promise<number> {
  const taken = await page.screenshot({
    element,
    base64: true,
    save: false,
  });
  const picture = new Image();
  picture.src = `data:image/png;base64,${taken}`;
  await picture.decode();
  const range = document.createRange();
  range.selectNodeContents(element);
  const words = range.getBoundingClientRect();
  const whole = element.getBoundingClientRect();
  const scale = picture.width / whole.width;
  const canvas = new OffscreenCanvas(picture.width, picture.height);
  const context = canvas.getContext("2d");
  context?.drawImage(picture, 0, 0);
  const { data = [] } =
    context?.getImageData(
      (words.x - whole.x) * scale,
      (words.y - whole.y) * scale,
      words.width * scale,
      words.height * scale,
    ) ?? {};
  const seen = Array.from({ length: data.length / 4 }, (_, pixel) =>
    luminance([...data.slice(pixel * 4, pixel * 4 + 3)]),
  );
  return (Math.max(...seen) + 0.05) / (Math.min(...seen) + 0.05);
}

/** platform/staff-interface/accessibility#Mark chosen in the colours of the system */
test.each(["light", "dark"])(
  "in the %s colours a system forces, the words of what is chosen are read, and it is apart from the others",
  async (scheme) => {
    onTestFinished(async () => {
      await cdp().send("Emulation.setEmulatedMedia", { features: [] });
    });
    await cdp().send("Emulation.setEmulatedMedia", {
      features: [
        { name: "forced-colors", value: "active" },
        { name: "prefers-color-scheme", value: scheme },
      ],
    });
    const { host } = showScreen(
      <>
        <Button isPressed>2</Button>
        <Button isPressed={false}>3</Button>
      </>,
    );
    const chosen = buttonOf(host, "2");
    expect(await contrastOfWords(chosen)).toBeGreaterThan(4.5);
    expect(getComputedStyle(chosen).backgroundColor).not.toBe(
      getComputedStyle(buttonOf(host, "3")).backgroundColor,
    );
  },
);
