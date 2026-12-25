import { storedSaves } from "@provatia/browser-testing/indexed-db";
import type { AttemptId } from "@provatia/kernel-client";
import { beforeEach, describe, expect, inject, test, vi } from "vitest";

import {
  AttemptController,
  forgetHighlights,
  type HeldHighlight,
  type HighlightId,
  HIGHLIGHTS_DATABASE_NAME,
  MAX_HIGHLIGHTS,
  memoryStore,
  StoreUnansweredError,
} from "../src/index.ts";
import { pass } from "./clock.ts";
import { firstSnapshot } from "./first-snapshot.ts";
import { FIRST_ITEM, ScriptedKernel } from "./scripted-kernel.ts";

const PASSAGE = { kind: "stimulus", identifier: "passage-1" } as const;

/** The highlight of "two moons" in "Mars has two moons". */
const TWO_MOONS = [PASSAGE, 9, 18, "two moons"] as const;

/** The highlights of the device, as they are stored. */
function heldOnDevice(): Promise<unknown[]> {
  return storedSaves({
    database: HIGHLIGHTS_DATABASE_NAME,
    store: "highlights",
  });
}

/** A highlight of `attempt` as the device holds it, of the record version. */
function record(attempt: AttemptId, changed: Partial<HeldHighlight> = {}) {
  return {
    version: 1,
    id: "0d9c1d0e-5a4e-4f7e-9c1a-6b2f8e3d4c5b" as HighlightId,
    attempt,
    region: { kind: "item", identifier: FIRST_ITEM },
    start: 0,
    end: 4,
    text: "Mars",
    note: "Ani's note",
    ...changed,
  };
}

beforeEach(async () => {
  await forgetHighlights();
});

/** player/attempt-controller#Highlights over a reload */
test("a highlight and its note made before the page is reloaded are held with the attempt", async () => {
  const kernel = new ScriptedKernel();
  const first = await kernel.open(memoryStore());
  const highlight = (await first.highlights()).highlight(...TWO_MOONS);
  (await first.highlights()).writeNote(highlight.id, "Check the year");
  first.close();
  const reloaded = await kernel.open(memoryStore());
  await reloaded.highlights();
  try {
    await expect
      .poll(() => reloaded.snapshot.highlights)
      .toEqual([{ ...highlight, note: "Check the year" }]);
  } finally {
    reloaded.close();
  }
});

/** player/attempt-controller#Highlight over the bound */
test("a highlight beyond the 500 an attempt holds is refused, and the 500 are kept", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(memoryStore());
  try {
    for (let start = 0; start < MAX_HIGHLIGHTS; start += 1) {
      (await controller.highlights()).highlight(PASSAGE, start, start + 1, "M");
    }
    const highlighting = await controller.highlights();
    expect(() => highlighting.highlight(...TWO_MOONS)).toThrow(
      new RangeError("an attempt holds at most 500 highlights"),
    );
    expect(controller.snapshot.highlights).toHaveLength(500);
  } finally {
    controller.close();
  }
});

/** player/attempt-controller#Notes never sent */
test("no request carries a highlight or a note, through to the end of the attempt", async () => {
  const kernel = new ScriptedKernel();
  const sent: string[] = [];
  const controller = await AttemptController.open(
    {
      baseUrl: "https://kernel.example",
      candidateSessionToken: `ten_06hzp1s2bq4m9c7xk3d5r8tvwa_${"a".repeat(64)}`,
      fetch: (input, init) => {
        sent.push(String(input instanceof Request ? input.url : input));
        sent.push(typeof init?.body === "string" ? init.body : "");
        return kernel.fetch(input, init);
      },
    },
    { store: memoryStore() },
  );
  try {
    const highlight = (await controller.highlights()).highlight(...TWO_MOONS);
    (await controller.highlights()).writeNote(highlight.id, "Check the year");
    await controller.end();
    expect(controller.snapshot.state).toBe("completed");
    expect(
      sent.filter((part) => /Check the year|two moons/.test(part)),
    ).toEqual([]);
    expect(sent.length).toBeGreaterThan(0);
  } finally {
    controller.close();
  }
});

test("a highlight taken off is removed with its note, and the note of another is changed", async () => {
  const kernel = new ScriptedKernel();
  const first = await kernel.open(memoryStore());
  const taken = (await first.highlights()).highlight(...TWO_MOONS);
  const kept = (await first.highlights()).highlight(
    { kind: "item", identifier: FIRST_ITEM },
    0,
    4,
    "Mars",
  );
  (await first.highlights()).writeNote(taken.id, "Check the year");
  (await first.highlights()).writeNote(kept.id, "Red");
  (await first.highlights()).writeNote(kept.id, "");
  (await first.highlights()).removeHighlight(taken.id);
  expect(first.snapshot.highlights).toEqual([kept]);
  first.close();
  const reloaded = await kernel.open(memoryStore());
  await reloaded.highlights();
  try {
    await expect.poll(() => reloaded.snapshot.highlights).toEqual([kept]);
  } finally {
    reloaded.close();
  }
});

test("a note of more than 2,000 characters, and a highlight whose text is not as long as its passage, are refused", async () => {
  const kernel = new ScriptedKernel();
  const controller = await kernel.open(memoryStore());
  try {
    const { id } = (await controller.highlights()).highlight(...TWO_MOONS);
    const highlighting = await controller.highlights();
    expect(() => {
      highlighting.writeNote(id, "a".repeat(2001));
    }).toThrow(RangeError);
    expect(() => highlighting.highlight(PASSAGE, 0, 3, "Mars")).toThrow(
      RangeError,
    );
    (await controller.highlights()).writeNote(id, "a".repeat(2000));
    expect(controller.snapshot.highlights).toMatchObject([
      { note: "a".repeat(2000) },
    ]);
  } finally {
    controller.close();
  }
});

describe.runIf(inject("environment") === "browser")("IndexedDB", () => {
  test("a highlight is held as a record of version 1 with its attempt", async () => {
    const kernel = new ScriptedKernel();
    const controller = await kernel.open(memoryStore());
    try {
      const highlight = (await controller.highlights()).highlight(...TWO_MOONS);
      await expect
        .poll(heldOnDevice)
        .toEqual([
          { version: 1, ...highlight, attempt: controller.snapshot.attempt },
        ]);
    } finally {
      controller.close();
    }
  });

  /** player/attempt-controller#Highlights of an attempt that ended */
  test("ending the attempt removes its highlights and notes from the device", async () => {
    const kernel = new ScriptedKernel();
    const controller = await kernel.open(memoryStore());
    try {
      (await controller.highlights()).writeNote(
        (await controller.highlights()).highlight(...TWO_MOONS).id,
        "Check the year",
      );
      await expect.poll(heldOnDevice).toHaveLength(1);
      await controller.end();
      expect(controller.snapshot.highlights).toEqual([]);
      await expect.poll(heldOnDevice).toEqual([]);
      // Made afterwards, as in the review, they are not held either.
      const highlighting = await controller.highlights();
      highlighting.writeNote(highlighting.highlight(...TWO_MOONS).id, "Mars");
      expect(await heldOnDevice()).toEqual([]);
    } finally {
      controller.close();
    }
  });

  /** player/attempt-controller#Highlights of an attempt that ended */
  test("an attempt that another connection ends leaves no highlight on the device", async () => {
    const kernel = new ScriptedKernel();
    const controller = await kernel.open(memoryStore());
    try {
      (await controller.highlights()).highlight(...TWO_MOONS);
      await expect.poll(heldOnDevice).toHaveLength(1);
      kernel.endElsewhere();
      await firstSnapshot(
        controller,
        (snapshot) => snapshot.state === "completed",
      );
      await expect.poll(heldOnDevice).toEqual([]);
    } finally {
      controller.close();
    }
  });

  /** player/attempt-controller#Next candidate at the same computer */
  test("opening an attempt removes the highlights another attempt left on the device", async () => {
    const kernel = new ScriptedKernel();
    const first = await kernel.open(memoryStore());
    (await first.highlights()).highlight(...TWO_MOONS);
    first.close();
    const other = "att_06hzp1s9q4d4m8qz7v3d5r8tvx" as AttemptId;
    await storedSaves({
      database: HIGHLIGHTS_DATABASE_NAME,
      store: "highlights",
      put: [record(other)],
    });
    const controller = await kernel.open(memoryStore());
    await controller.highlights();
    try {
      await expect
        .poll(async () =>
          (await heldOnDevice()).map((held) => (held as HeldHighlight).attempt),
        )
        .toEqual([controller.snapshot.attempt]);
    } finally {
      controller.close();
    }
  });

  /** player/attempt-controller#Attempt continued on another computer */
  test("forgetting the highlights removes every highlight and note from the device", async () => {
    const kernel = new ScriptedKernel();
    const controller = await kernel.open(memoryStore());
    (await controller.highlights()).writeNote(
      (await controller.highlights()).highlight(...TWO_MOONS).id,
      "Check the year",
    );
    controller.close();
    await expect.poll(heldOnDevice).toHaveLength(1);
    await forgetHighlights();
    expect(await heldOnDevice()).toEqual([]);
  });

  /** player/attempt-controller#Highlight the device does not answer for */
  test("a highlight and its note that the device does not answer for stay shown, and its silence is told once", async () => {
    const kernel = new ScriptedKernel();
    const controller = await kernel.open(memoryStore());
    const highlighting = await controller.highlights();
    await heldOnDevice();
    const failures = new Set<Error>();
    controller.subscribe(({ failure }) => {
      if (failure !== undefined) {
        failures.add(failure);
      }
    });
    vi.useFakeTimers();
    // Of a transaction that WebKit leaves pending, no event is dispatched.
    const silent = vi
      .spyOn(IDBDatabase.prototype, "transaction")
      .mockReturnValue({
        objectStore: () => ({ put: () => undefined }),
        commit: () => undefined,
      } as unknown as IDBTransaction);
    try {
      const { id } = highlighting.highlight(...TWO_MOONS);
      highlighting.writeNote(id, "Check the year");
      await pass(5000);
      highlighting.writeNote(id, "Check the year again");
      await pass(5000);
      expect([...failures]).toEqual([new StoreUnansweredError()]);
      expect(controller.snapshot.highlights).toMatchObject([
        { note: "Check the year again" },
      ]);
    } finally {
      silent.mockRestore();
      vi.useRealTimers();
      controller.close();
    }
  });

  test("a highlight on the device that is out of bounds, or of another version, is not shown, and the others are", async () => {
    const kernel = new ScriptedKernel();
    const first = await kernel.open(memoryStore());
    const { attempt } = first.snapshot;
    first.close();
    const shown = record(attempt);
    await storedSaves({
      database: HIGHLIGHTS_DATABASE_NAME,
      store: "highlights",
      put: [
        shown,
        record(attempt, { id: "1" as HighlightId, note: "a".repeat(2001) }),
        record(attempt, { id: "2" as HighlightId, end: 3 }),
        { ...record(attempt, { id: "3" as HighlightId }), version: 2 },
      ],
    });
    const reloaded = await kernel.open(memoryStore());
    await reloaded.highlights();
    try {
      await expect
        .poll(() => reloaded.snapshot.highlights)
        .toEqual([
          {
            id: shown.id,
            region: shown.region,
            start: shown.start,
            end: shown.end,
            text: shown.text,
            note: shown.note,
          },
        ]);
    } finally {
      reloaded.close();
    }
  });
});
