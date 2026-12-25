import { expect, test } from "vitest";

import {
  fileData,
  fileReference,
  fileValue,
  givenFile,
  withFileData,
} from "../src/file-response.ts";

/** The first line of a PDF document of version 1.7. */
const PDF = "%PDF-1.7\n";

/** A candidate file the kernel keeps. */
const FILE = "fil_01m92qm4c5f3nsz7q8vbe7x2kd";

test("a response holding a file with its media type and its bytes in base64 is a file to upload", async () => {
  const file = givenFile({
    base: {
      file: { name: "report.pdf", mime: "application/pdf", data: btoa(PDF) },
    },
  });
  expect(file?.name).toBe("report.pdf");
  expect(file?.file.type).toBe("application/pdf");
  expect(await file?.file.text()).toBe(PDF);
});

test("a drawing, a file without a name, is a file to upload without one", () => {
  const file = givenFile({
    base: { file: { mime: "image/png", data: "iVBORw0KGgo=" } },
  });
  expect(file?.name).toBeUndefined();
  expect(file?.file.size).toBe(8);
});

test("a file the kernel recorded, a file whose data is not base64, and a value of another type are no file to upload", () => {
  const recorded = {
    base: {
      file: {
        name: "report.pdf",
        mime: "application/pdf",
        id: "fil_01m92qm4c5f3nsz7q8vbe7x2kd",
      },
    },
  };
  const garbled = {
    base: {
      file: { name: "report.pdf", mime: "application/pdf", data: "%PDF" },
    },
  };
  const choice = { base: { identifier: "ChoiceB" } };
  for (const value of [recorded, garbled, choice]) {
    expect(givenFile(value)).toBeUndefined();
  }
});

test("a file given as a response holds its media type, its name, and its bytes in base64", async () => {
  expect(
    await fileValue(new Blob([PDF], { type: "application/pdf" }), "report.pdf"),
  ).toEqual({
    base: {
      file: { name: "report.pdf", mime: "application/pdf", data: btoa(PDF) },
    },
  });
});

test("a file of a type the browser does not know is given as arbitrary bytes", async () => {
  expect(await fileValue(new Blob([PDF]))).toEqual({
    base: { file: { mime: "application/octet-stream", data: btoa(PDF) } },
  });
});

test("a file larger than one conversion keeps its bytes from base64 and back", async () => {
  const bytes = Uint8Array.from({ length: 100_000 }, (_, index) => index % 256);
  const value = await fileValue(new Blob([bytes], { type: "image/png" }));
  const file = givenFile(value);
  expect(new Uint8Array((await file?.file.arrayBuffer()) ?? [])).toEqual(bytes);
});

test("a file the kernel recorded refers to its candidate file until its bytes are given", () => {
  const recorded = {
    base: { file: { name: "report.pdf", mime: "application/pdf", id: FILE } },
  };
  expect(fileReference(recorded)).toBe(FILE);
  expect(fileData(recorded)).toBeUndefined();
  const shown = withFileData(recorded, btoa(PDF));
  expect(shown).toEqual({
    base: {
      file: {
        name: "report.pdf",
        mime: "application/pdf",
        id: FILE,
        data: btoa(PDF),
      },
    },
  });
  expect(fileReference(shown)).toBeUndefined();
  expect(fileData(shown)).toBe(btoa(PDF));
  expect(fileReference({ base: { identifier: "ChoiceB" } })).toBeUndefined();
});
