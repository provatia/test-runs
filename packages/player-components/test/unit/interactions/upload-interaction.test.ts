import { nextEvent } from "@provatia/browser-testing/events";
import { MAX_FILE_BYTES } from "@provatia/kernel-client";
import { activate, MODALITIES } from "@provatia/player-testing/modalities";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { itemMarkup } from "../../../samples/items.ts";
import {
  ResponseChangedEvent,
  ResponseDelayedEvent,
  ResponseKeptEvent,
} from "../../../src/index.ts";
import { INDONESIAN } from "../../../src/locales/indonesian.ts";
import { partOf, placeInteraction, type Placement } from "../../placed-item.ts";

/**
 * An upload interaction of files of the types `type`, a PDF or a plain text
 * where not given, placed as `shown` asks, and its file input.
 */
async function placeUpload(
  shown?: Placement,
  type = "application/pdf text/plain",
) {
  const placed = await placeInteraction(
    itemMarkup(
      `<qti-upload-interaction response-identifier="RESPONSE" type="${type}"><qti-prompt>Upload your report.</qti-prompt></qti-upload-interaction>`,
      '<qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>',
    ),
    "provatia-upload-interaction",
    shown,
  );
  const input =
    placed.component.shadowRoot?.querySelector<HTMLInputElement>(
      'input[type="file"]',
    );
  if (!input) {
    throw new Error("the interaction shows no file input");
  }
  return { ...placed, input };
}

/**
 * Chooses `file` in `input` as the browser does, for a file whose reading
 * or size a test sets, which the browser's own choice would copy.
 */
function choose(input: HTMLInputElement, file: File): void {
  Object.defineProperty(input, "files", { value: [file], configurable: true });
  input.dispatchEvent(new Event("change"));
}

/**
 * A text file named `name`, whose bytes `read` gives when it is read, of
 * `size` bytes where given.
 */
function textFile(
  name: string,
  read: () => Promise<ArrayBuffer>,
  size?: number,
): File {
  const file = Object.assign(new File([name], name, { type: "text/plain" }), {
    arrayBuffer: read,
  });
  if (size !== undefined) {
    Object.defineProperty(file, "size", { value: size });
  }
  return file;
}

/** The message the upload interaction `component` shows, if any. */
function messageOf(component: HTMLElement): string | undefined {
  return component.shadowRoot
    ?.querySelector('[role="alert"]')
    ?.textContent.trim();
}

/**
 * player/rendering#Upload
 */
test("choosing a file of a type the interaction accepts records the file with its name, its type, and its bytes", async () => {
  const { component, input, reported } = await placeUpload();
  expect(input.accept).toBe("application/pdf,text/plain");
  await Promise.all([
    nextEvent(component, ResponseChangedEvent.type),
    userEvent.upload(
      input,
      new File(["Phobos and Deimos"], "moons.txt", { type: "text/plain" }),
    ),
  ]);
  expect(reported.get("RESPONSE")).toEqual({
    base: {
      file: {
        name: "moons.txt",
        mime: "text/plain",
        data: btoa("Phobos and Deimos"),
      },
    },
  });
  await component.updateComplete;
  expect(
    component.shadowRoot
      ?.querySelector(".chosen")
      ?.textContent.replace(/\s+/g, " ")
      .trim(),
  ).toBe("Chosen: moons.txt");
});

test("read-only, the control that chooses a file refuses the pointer, touch, and the keyboard, and opens no choice of a file", async () => {
  const { component, input, reported } = await placeUpload({
    readOnly: true,
  });
  let opened = 0;
  input.addEventListener("click", (event) => {
    event.preventDefault();
    opened += 1;
  });
  const choose = partOf(component, "#choose", "control that chooses a file");
  for (const modality of MODALITIES) {
    await activate(choose, modality);
  }
  expect(component.shadowRoot?.activeElement).toBe(choose);
  expect(opened).toBe(0);
  expect(choose.getAttribute("aria-disabled")).toBe("true");
  expect(component.response).toBeUndefined();
  expect(reported).toEqual(new Map());
});

test("a file of a type the interaction refuses is neither read nor recorded, and a message says so", async () => {
  const { component, input, reported } = await placeUpload();
  let isRead = false;
  choose(
    input,
    Object.assign(
      new File(["not a report"], "moons.png", { type: "image/png" }),
      {
        arrayBuffer: () => {
          isRead = true;
          return new Blob(["not a report"]).arrayBuffer();
        },
      },
    ),
  );
  await component.updateComplete;
  expect(isRead).toBe(false);
  expect(reported.has("RESPONSE")).toBe(false);
  expect(
    component.shadowRoot?.querySelector('[role="alert"]')?.textContent.trim(),
  ).toBe("This type of file is not accepted.");
});

/** INT-136 */
test("an interaction of files of any type takes one of a type the browser does not know", async () => {
  const { item, input, reported } = await placeUpload(undefined, "*/*");
  expect(input.accept).toBe("");
  choose(input, new File(["Phobos"], "moons.dat"));
  await item.readResponses();
  expect(reported.get("RESPONSE")).toMatchObject({
    base: { file: { name: "moons.dat", mime: "application/octet-stream" } },
  });
});

/** player/rendering#File of a type that the browser does not know */
test.each([
  ["Moons.IPYNB", "application/x-ipynb+json"],
  ["moons.tex", "text/x-tex"],
])(
  "%s, whose type the browser does not know, is taken where the interaction names that type",
  async (name, mime) => {
    const { item, input, reported } = await placeUpload(
      undefined,
      `application/pdf ${mime}`,
    );
    choose(input, new File(["Phobos"], name));
    await item.readResponses();
    expect(reported.get("RESPONSE")).toMatchObject({
      base: { file: { name, mime, data: btoa("Phobos") } },
    });
  },
);

test("a file of neither a type nor an extension that the interaction names is refused", async () => {
  const { component, input, reported } = await placeUpload(
    undefined,
    "application/pdf image/*",
  );
  for (const name of ["moons.dat", "moons", "moons.*"]) {
    choose(input, new File(["Phobos"], name));
    await component.updateComplete;
    expect(messageOf(component)).toBe("This type of file is not accepted.");
  }
  expect(reported.has("RESPONSE")).toBe(false);
});

test("a file larger than the kernel accepts is neither read nor recorded, and a message states the largest size", async () => {
  const { component, input, reported } = await placeUpload();
  let isRead = false;
  choose(
    input,
    textFile(
      "moons.txt",
      () => {
        isRead = true;
        return new Blob(["moons.txt"]).arrayBuffer();
      },
      MAX_FILE_BYTES + 1,
    ),
  );
  await component.updateComplete;
  expect(messageOf(component)).toBe(
    "This file is larger than 20 MB, the most that can be sent.",
  );
  expect(isRead).toBe(false);
  expect(reported.has("RESPONSE")).toBe(false);
  component.locale = INDONESIAN;
  await component.updateComplete;
  expect(messageOf(component)).toBe(
    "Berkas ini lebih besar dari 20 MB, ukuran terbesar yang bisa dikirim.",
  );
});

test("a file the browser cannot read is not recorded, and a message says so", async () => {
  const { component, input, reported } = await placeUpload();
  choose(
    input,
    textFile("moons.txt", () =>
      Promise.reject(new DOMException("the file is gone", "NotReadableError")),
    ),
  );
  await expect
    .poll(() => messageOf(component))
    .toBe("This file cannot be read.");
  expect(reported.get("RESPONSE")).toEqual({ base: null });
});

test("a file whose read ends after a later file is chosen is not recorded", async () => {
  const { component, input } = await placeUpload();
  const recorded: unknown[] = [];
  component.addEventListener(ResponseChangedEvent.type, (event) => {
    recorded.push(event.value);
  });
  const firstRead = Promise.withResolvers<ArrayBuffer>();
  choose(
    input,
    textFile("first.txt", () => firstRead.promise),
  );
  choose(input, new File(["second"], "second.txt", { type: "text/plain" }));
  await expect.poll(() => recorded.length).toBe(1);
  firstRead.resolve(await new Blob(["first"]).arrayBuffer());
  // A third file, read after the first, marks that the first's read ended.
  choose(input, new File(["third"], "third.txt", { type: "text/plain" }));
  await expect.poll(() => recorded.length).toBe(2);
  expect(recorded).toMatchObject([
    { base: { file: { name: "second.txt" } } },
    { base: { file: { name: "third.txt" } } },
  ]);
});

test("an item asked for its responses as a chosen file is read gives them once the file is recorded", async () => {
  const { item, input, reported } = await placeUpload();
  const read = Promise.withResolvers<ArrayBuffer>();
  choose(
    input,
    textFile("moons.txt", () => read.promise),
  );
  const asked = item.readResponses();
  read.resolve(await new Blob(["Phobos"]).arrayBuffer());
  await asked;
  expect(reported.get("RESPONSE")).toMatchObject({
    base: { file: { name: "moons.txt" } },
  });
});

test("a file chosen before the item became read-only is recorded once it is read", async () => {
  const { item, input, reported } = await placeUpload();
  const read = Promise.withResolvers<ArrayBuffer>();
  choose(
    input,
    textFile("moons.txt", () => read.promise),
  );
  item.readOnly = true;
  await item.updateComplete;
  read.resolve(await new Blob(["Phobos"]).arrayBuffer());
  await item.readResponses();
  expect(reported.get("RESPONSE")).toMatchObject({
    base: { file: { name: "moons.txt" } },
  });
});

/** player/rendering#File being read */
test("a file being read is said to be, as a status, and told of as an answer still to be given", async () => {
  const { item, component, input } = await placeUpload();
  let delays = 0;
  item.addEventListener(ResponseDelayedEvent.type, () => {
    delays += 1;
  });
  const status = () =>
    component.shadowRoot
      ?.querySelector('[role="status"]')
      ?.textContent.replace(/\s+/g, " ")
      .trim();
  expect(status()).toBe("");
  const read = Promise.withResolvers<ArrayBuffer>();
  choose(
    input,
    textFile("moons.txt", () => read.promise),
  );
  await component.updateComplete;
  expect(status()).toBe("Reading the file");
  expect(delays).toBe(1);
  read.resolve(await new Blob(["Phobos"]).arrayBuffer());
  await item.readResponses();
  await component.updateComplete;
  expect(status()).toBe("Chosen: moons.txt");
});

test("a file refused while another is read leaves that one to be recorded", async () => {
  const { item, component, input, reported } = await placeUpload();
  const read = Promise.withResolvers<ArrayBuffer>();
  choose(
    input,
    textFile("moons.txt", () => read.promise),
  );
  choose(input, new File(["a picture"], "moons.png", { type: "image/png" }));
  const asked = item.readResponses();
  read.resolve(await new Blob(["Phobos"]).arrayBuffer());
  await asked;
  await component.updateComplete;
  expect(reported.get("RESPONSE")).toMatchObject({
    base: { file: { name: "moons.txt" } },
  });
  expect(messageOf(component)).toBe("This type of file is not accepted.");
});

test("a file that cannot be read leaves the one chosen before, which is given again", async () => {
  const { item, component, input, reported } = await placeUpload();
  choose(input, new File(["Phobos"], "moons.txt", { type: "text/plain" }));
  await item.readResponses();
  reported.clear();
  choose(
    input,
    textFile("gone.txt", () => Promise.reject(new Error("the file is gone"))),
  );
  await item.readResponses();
  await component.updateComplete;
  expect(messageOf(component)).toBe("This file cannot be read.");
  expect(reported.get("RESPONSE")).toMatchObject({
    base: { file: { name: "moons.txt" } },
  });
});

test("a file that cannot be read over one the kernel alone holds is told of as no change, and nothing is recorded", async () => {
  const responses = {
    RESPONSE: { base: { file: { name: "moons.txt", mime: "text/plain" } } },
  };
  const { item, component, input, reported } = await placeUpload({
    responses,
  });
  const events: string[] = [];
  for (const type of [
    ResponseDelayedEvent.type,
    ResponseChangedEvent.type,
    ResponseKeptEvent.type,
  ]) {
    item.addEventListener(type, () => events.push(type));
  }
  const kept = nextEvent(item, ResponseKeptEvent.type);
  choose(
    input,
    textFile("gone.txt", () => Promise.reject(new Error("the file is gone"))),
  );
  await kept;
  await item.readResponses();
  await component.updateComplete;
  expect(messageOf(component)).toBe("This file cannot be read.");
  expect(events).toEqual([ResponseDelayedEvent.type, ResponseKeptEvent.type]);
  expect(reported.has("RESPONSE")).toBe(false);
});

/** player/rendering#File cleared */
test("a file is cleared and restored by the control beneath it, on the page that holds its bytes", async () => {
  const { item, component, input, reported } = await placeUpload();
  choose(input, new File(["Phobos"], "moons.txt", { type: "text/plain" }));
  await item.readResponses();
  await component.updateComplete;
  const answer = reported.get("RESPONSE");
  const control = partOf(component, ".clear", "control that clears");
  // One still being read when the answer is cleared is none of it.
  const read = Promise.withResolvers<ArrayBuffer>();
  choose(
    input,
    textFile("later.txt", () => read.promise),
  );
  await userEvent.click(control);
  expect(reported.get("RESPONSE")).toEqual({ base: null });
  read.resolve(await new Blob(["Deimos"]).arrayBuffer());
  await item.readResponses();
  expect(reported.get("RESPONSE")).toEqual({ base: null });
  expect(partOf(component, ".chosen", "status").textContent.trim()).toBe("");
  await userEvent.click(control);
  expect(reported.get("RESPONSE")).toEqual(answer);
});

test("a file that the kernel alone holds is cleared, and the focus goes to the control that chooses another", async () => {
  const responses = {
    RESPONSE: { base: { file: { name: "moons.txt", mime: "text/plain" } } },
  };
  const { component, reported } = await placeUpload({ responses });
  const control = partOf(component, ".clear", "control that clears");
  control.focus();
  await userEvent.keyboard("{Enter}");
  await component.updateComplete;
  expect(reported.get("RESPONSE")).toEqual({ base: null });
  expect(control.checkVisibility({ visibilityProperty: true })).toBe(false);
  expect(component.shadowRoot?.activeElement).toBe(
    partOf(component, "#choose", "control that chooses a file"),
  );
});
