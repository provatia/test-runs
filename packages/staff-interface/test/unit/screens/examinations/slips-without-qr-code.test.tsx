import type { DisclosedAccessCode } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";
import { expect, onTestFinished, test, vi } from "vitest";

import { Button } from "../../../../src/components/index.ts";
import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { Slips } from "../../../../src/screens/examinations/slips.tsx";
import {
  buttonOf,
  drawn,
  press,
  settle,
  showScreen,
} from "../../../support.tsx";
import { DRAFT } from "./support.ts";

const connection = vi.hoisted(() => ({ isLost: false }));

// While the connection is lost, no other part of the interface loads.
vi.mock(
  import("../../../../src/locales/imported-once.ts"),
  async (importOriginal) => {
    const original = await importOriginal();
    return {
      ...original,
      importedOnce<Value>(load: () => Promise<Value>) {
        return original.importedOnce(async () => {
          if (connection.isLost) {
            throw new TypeError("Failed to fetch");
          }
          return load();
        });
      },
    };
  },
);

const WORDS = EXAMINATIONS.examinations;

const CODES: readonly DisclosedAccessCode[] = ["ent_1", "ent_2", "ent_3"].map(
  (entry) => ({
    entry,
    room: null,
    name: "Budi Santoso",
    reference: "2027-0042",
    access_code: "AAAABBBBCCCC",
    entry_url: "https://platform.example/candidate/#AAAABBBBCCCC",
    attempt_open: false,
  }),
);

/** The slips, and the button that prints them. */
function Printed(): ReactNode {
  const [isPrinting, setPrinting] = useState(false);
  return (
    <>
      <Button onPress={() => setPrinting(true)}>{WORDS.print}</Button>
      <Slips
        codes={CODES}
        title="UTBK"
        hoursIn={() => DRAFT}
        photo={{ is: "none" }}
        othersElsewhere={undefined}
        isPrinting={isPrinting}
        setPrinting={setPrinting}
      />
    </>
  );
}

/** platform/staff-interface/examinations#QR code that does not load */
test("a print says that the slips lack their QR code, and holds each once it has loaded and is drawn", async () => {
  // An image is drawn a moment after it has come, as in Firefox and Safari.
  const images = new Set<HTMLImageElement>();
  vi.spyOn(HTMLImageElement.prototype, "complete", "get").mockImplementation(
    function (this: HTMLImageElement) {
      return images.has(this);
    },
  );
  vi.spyOn(HTMLImageElement.prototype, "decode").mockImplementation(
    async function (this: HTMLImageElement) {
      await drawn();
      images.add(this);
    },
  );
  /** How many QR codes each print found drawn. */
  const prints: number[] = [];
  vi.spyOn(window, "print").mockImplementation(() => {
    prints.push(images.size);
  });
  onTestFinished(() => {
    vi.restoreAllMocks();
  });
  connection.isLost = true;
  const { host } = showScreen(<Printed />);
  press(buttonOf(host, WORDS.print));
  await expect
    .poll(() => document.querySelector("dialog")?.textContent)
    .toContain(WORDS.slipsWithoutQrCode(3));
  expect(prints).toEqual([]);

  connection.isLost = false;
  settle();
  buttonOf(document.body, ENGLISH.retry).click();
  await expect.poll(() => prints).toEqual([3]);
});
