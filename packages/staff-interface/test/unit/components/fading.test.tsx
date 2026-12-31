import "@provatia/tokens/tokens.css";
import { expect, onTestFinished, test } from "vitest";
import { cdp } from "vitest/browser";

import "../../../src/components/components.css";
import { Rows } from "../../../src/components/index.ts";
import "../../../src/staff.css";
import { showScreen } from "../../support.tsx";

const rows = (isAwaited: boolean) => (
  <Rows
    label="Candidates"
    rows={["Ani"]}
    rowKey={(name) => name}
    isAwaitingOthers={isAwaited}
  >
    {(name) => <li>{name}</li>}
  </Rows>
);
const form = (isAwaited: boolean) => (
  <form className="staff-form" inert={isAwaited} />
);

/** platform/staff-interface/accessibility#Quick answer where less motion is asked for */
test.each([
  ["a list asked for anew", rows],
  ["a form that is being saved", form],
])(
  "where less motion is asked for, %s waits a moment before it fades, so that a quick answer makes nothing blink",
  async (_, content) => {
    onTestFinished(async () => {
      await cdp().send("Emulation.setEmulatedMedia", { features: [] });
    });
    await cdp().send("Emulation.setEmulatedMedia", {
      features: [{ name: "prefers-reduced-motion", value: "reduce" }],
    });
    const { host, show } = showScreen(content(false));
    const shown = host.querySelector("ul, form") ?? host;
    expect(getComputedStyle(shown).opacity).toBe("1");
    show(content(true));
    const opacityAt = (milliseconds: number) => {
      for (const fading of shown.getAnimations()) {
        fading.pause();
        fading.currentTime = milliseconds;
      }
      return getComputedStyle(shown).opacity;
    };
    expect(opacityAt(210)).toBe("1");
    expect(opacityAt(220)).toBe("0.4");
  },
);
