/** What an import asks where names of the package are in use here. */
import { expect, test } from "vitest";

import { ENGLISH } from "../../../../src/locales/english.ts";
import { ENGLISH as ITEM_BANK } from "../../../../src/locales/item-bank/english.ts";
import { ImportPackage } from "../../../../src/screens/item-bank/import.tsx";
import { asIdentifier } from "../../../../src/screens/item-bank/same-names.tsx";
import {
  answerRequests,
  buttonOf,
  chooseFile,
  drawn,
  press,
  showScreen,
  typeAtOnce,
} from "../../../support.tsx";

const { sameNames: WORDS, storedHeading } = ITEM_BANK.itemBank;

/** The refusal of a package with `count` names in use, of `documents`. */
function refusalOf(count: number, documents: readonly object[]): Response {
  return Response.json(
    {
      status: 409,
      code: "qti_identifier_in_use",
      detail: "in use",
      identifiers_in_use: { count, documents },
    },
    { status: 409, headers: { "Content-Type": "application/problem+json" } },
  );
}

/** The refusal of a package of which a name is in use, as `title` here. */
function inUse(identifier: string, title: string, count = 1): Response {
  const pair = {
    file: "q1.xml",
    qti_identifier: identifier,
    title: "First king",
    content: "itm_1",
    content_title: title,
    version: 1,
  };
  return refusalOf(count, [pair]);
}

/** The import of `Kings.zip`, sent once, where `held` is in use by its path. */
async function importKings(held: Readonly<Record<string, Response>>) {
  const requests = answerRequests(
    (path) => held[path] ?? Response.json({ content: [] }, { status: 201 }),
  );
  const { host } = showScreen(<ImportPackage />);
  const submit = buttonOf(host, ENGLISH.files.import);
  await chooseFile(submit, "Kings.zip");
  const send = async () => {
    press(submit);
    await drawn();
  };
  await send();
  const pick = async (label: string) => {
    const radios = host.querySelectorAll<HTMLInputElement>("[type=radio]");
    const radio = [...radios].find((each) =>
      each.closest("label")?.textContent.includes(label),
    );
    radio?.click();
    await drawn();
  };
  const cells = () =>
    [...host.querySelectorAll("tbody :is(th, td)")].map(
      ({ textContent }) => textContent,
    );
  const name = () => host.querySelector<HTMLInputElement>("[name=name]");
  return { host, requests, send, pick, cells, name };
}

/** platform/staff-interface/questions#Questions of another seller */
test("an import whose names are in use shows both contents, and stores the package under a name once they are said to be others", async () => {
  const { host, requests, send, pick, cells, name } = await importKings({
    "/v1/packages": inUse("q1", "Red planet", 12),
  });
  await expect
    .poll(cells)
    .toEqual(["q1", "First king", "Red planet, version 1"]);
  expect(host.textContent).toContain(WORDS.inUse(12));
  expect(host.textContent).toContain(WORDS.notYet(12, ""));
  expect(host.textContent).toContain(WORDS.more(2));
  expect(document.activeElement?.getAttribute("type")).toBe("radio");

  await send();
  expect(requests()).toEqual(["/v1/packages"]);
  await pick(WORDS.others);
  expect(name()?.value).toBe("Kings");
  expect(host.querySelector("[aria-invalid=true]")).toBeNull();
  await send();
  await expect
    .poll(() => host.textContent)
    .toContain(ITEM_BANK.itemBank.nothingNew);
  expect(requests()).toEqual([
    "/v1/packages",
    "/v1/packages?identifier_prefix=Kings-",
  ]);
  expect(cells()).toEqual([]);
});

/** The pairs of questions 1 to `count`, each titled by its number. */
function numbered(count: number): object[] {
  return Array.from({ length: count }, (_, index) => ({
    file: `soal${index + 1}.xml`,
    qti_identifier: `soal${index + 1}`,
    title: `Soal ${index + 1}`,
    content: `itm_${index + 1}`,
    content_title: `Soal ${index + 1}`,
    version: 2,
  }));
}

/** platform/staff-interface/questions#Questions titled by their numbers */
test("questions titled by their numbers are shown after what tells the packages apart, with a link that opens beside the page", async () => {
  const exam = {
    file: "test.xml",
    qti_identifier: "ujian",
    title: "Sejarah kelas 11",
    content: "tst_1",
    content_title: "Kimia kelas 10",
    version: 1,
  };
  const { host, cells } = await importKings({
    "/v1/packages": refusalOf(13, [...numbered(12), exam]),
  });
  await expect.poll(cells).toHaveLength(30);
  expect(cells().slice(0, 6)).toEqual([
    ...["ujian", "Sejarah kelas 11", "Kimia kelas 10, version 1"],
    ...["soal1", "Soal 1", "Soal 1, version 2"],
  ]);
  expect(host.textContent).not.toContain(WORDS.titledAlike);
  expect(host.textContent).toContain(WORDS.opensBeside);
  const links = [...host.querySelectorAll<HTMLAnchorElement>("tbody a")];
  expect(links[1]?.getAttribute("href")).toBe("/item-bank/itm_1/versions/2");
  expect(links.every(({ target }) => target === "_blank")).toBe(true);
  let isTaken: boolean | undefined;
  const taken = (event: Event) => {
    isTaken = event.defaultPrevented;
    event.preventDefault();
  };
  window.addEventListener("click", taken, { once: true });
  links[1]?.click();
  expect(isTaken).toBe(false);
});

/** platform/staff-interface/questions#Titles that tell nothing */
test("where every pair has one title, the page says that the titles do not tell", async () => {
  const { host, cells } = await importKings({
    "/v1/packages": refusalOf(12, numbered(12)),
  });
  await expect.poll(cells).toHaveLength(30);
  expect(host.textContent).toContain(WORDS.titledAlike);
  expect(host.textContent).toContain(WORDS.more(2));
});

/** platform/staff-interface/questions#Correction of another seller's package */
test("a corrected package is imported under its name as new versions", async () => {
  const { host, requests, send, pick, cells } = await importKings({
    "/v1/packages": inUse("q1", "Red planet"),
    "/v1/packages?identifier_prefix=Kings-": inUse("Kings-q1", "Last king"),
  });
  await expect.poll(cells).toContain("q1");
  await pick(WORDS.others);
  await send();
  await expect
    .poll(cells)
    .toEqual(["Kings-q1", "First king", "Last king, version 1"]);
  expect(host.textContent).toContain(WORDS.notYet(1, "Kings"));
  expect(host.textContent).toContain("Kings.zip");
  await pick(WORDS.same);
  await send();
  await expect.poll(requests).toHaveLength(3);
  expect(requests().at(-1)).toBe(
    "/v1/packages?new_versions=true&identifier_prefix=Kings-",
  );
});

/** platform/staff-interface/questions#Name that another package has */
test("a name under which other questions are here is not sent again", async () => {
  const { host, requests, send, pick, cells, name } = await importKings({
    "/v1/packages": inUse("q1", "Red planet"),
    "/v1/packages?identifier_prefix=Kings-": inUse(
      "Kings-q1",
      "King of hearts",
    ),
  });
  await expect.poll(cells).toContain("q1");
  await pick(WORDS.others);
  await send();
  await expect.poll(cells).toContain("Kings-q1");
  await pick(WORDS.others);
  await send();
  expect(host.textContent).toContain(WORDS.nameRule);
  expect(document.activeElement).toBe(name());
  typeAtOnce(name() ?? document.createElement("input"), " ! ");
  await send();
  expect(host.textContent).toContain(WORDS.nameMissing);
  expect(host.textContent).not.toContain(WORDS.nameRule);
  expect(document.activeElement).toBe(name());
  expect(requests()).toHaveLength(2);
  typeAtOnce(name() ?? document.createElement("input"), "Raja 2");
  await send();
  await expect.poll(requests).toHaveLength(3);
  expect(requests().at(-1)).toBe("/v1/packages?identifier_prefix=Raja-2-");
});

/** The refusal of a package for a fault of `file`, in line 7. */
function faulty(file: string): Response {
  const errors = [{ file, line: 7, column: 3, detail: "a fault" }];
  return Response.json(
    { status: 422, code: "invalid_content", detail: "", errors },
    { status: 422, headers: { "Content-Type": "application/problem+json" } },
  );
}

/** platform/staff-interface/questions#Same questions with a fault of their own */
test("the same questions are refused for a fault of their own, and not for a name", async () => {
  const { host, send, pick, cells } = await importKings({
    "/v1/packages": inUse("q1", "Red planet"),
    "/v1/packages?new_versions=true": faulty("settings.xml"),
  });
  await expect.poll(cells).toContain("q1");
  await pick(WORDS.same);
  await send();
  await expect.poll(cells).toContain("settings.xml");
  expect(host.textContent).not.toContain(WORDS.noName);
});

/** platform/staff-interface/questions#Package that takes no name */
test("a package that takes no name is refused with what its maker has to change, and can still be imported as the same questions", async () => {
  const { host, requests, send, pick, cells } = await importKings({
    "/v1/packages": inUse("q1", "Red planet"),
    "/v1/packages?identifier_prefix=Kings-": faulty("test.xml"),
  });
  await expect.poll(cells).toContain("q1");
  await pick(WORDS.others);
  await send();
  await expect.poll(cells).toContain("test.xml");
  expect(cells()).toContain("7");
  expect(host.textContent).toContain(WORDS.noName);
  await pick(WORDS.same);
  expect(host.textContent).toContain(WORDS.noName);
  await send();
  await expect.poll(requests).toHaveLength(3);
  expect(requests().at(-1)).toBe("/v1/packages?new_versions=true");
});

test("a package of names that are in use is asked about no more once another is chosen", async () => {
  const { host, requests, cells } = await importKings({
    "/v1/packages": inUse("q1", "Red planet"),
  });
  await expect.poll(cells).toContain("q1");
  await chooseFile(buttonOf(host, ENGLISH.files.import), "Planets.zip");
  await expect.poll(cells).toEqual([]);
  expect(host.textContent).not.toContain(storedHeading);
  expect(requests()).toHaveLength(1);
});

test.for([
  ["Kings", "Kings"],
  ["2027 Kings (final)", "_2027-Kings-final"],
  ["Sejarah & Raja", "Sejarah-Raja"],
  ["Cafe\u0301", "Caf\u00e9"],
  ["!", ""],
])("the name %s goes before an identifier as %s", ([name, word]) => {
  expect(asIdentifier(name ?? "")).toBe(word);
});
