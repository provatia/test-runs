/** What the lookup page says of a number that names no report. */
import type { Answer, ReportKeySet } from "@provatia/platform-client";
import { afterEach, expect, test, vi } from "vitest";

import { NOT_FOUND_STRINGS } from "../../../src/locales/not-found.ts";
import { notFound } from "../../../src/score-reports/not-found.ts";

const NUMBER = "7K3M9QX2T4HW8RNC";
const ORGANIZATION = "org_0190a7e2a1b47c3d8e9f0a1b2c3d4e5f";
const NAME = "Northfield";

/** What a report states of a candidate with a letter beyond ASCII. */
const PAYLOAD = {
  organization: ORGANIZATION,
  number: NUMBER,
  examination: "exam_0190a7e2a1b47c3d8e9f0a1b2c3d4e5f",
  examination_title: "Planets, January",
  name: "Zoë Müller",
  entry_number: 4817,
  completed_at: "2027-03-14T17:30:00Z",
  issued_at: "2027-03-14T17:31:00Z",
  outcomes: [{ identifier: "SCORE", value: 412, maximum: 550 }],
};

const PAIR = await crypto.subtle.generateKey("Ed25519", true, [
  "sign",
  "verify",
]);

const { x = "" } = await crypto.subtle.exportKey("jwk", PAIR.publicKey);

function part(value: unknown): string {
  return Buffer.from(JSON.stringify(value)).toString("base64url");
}

/** The fragment that holds `payload` signed under the key `K1`. */
async function signed(payload: unknown): Promise<string> {
  const input = `${part({ alg: "Ed25519", kid: "K1" })}.${part(payload)}`;
  const bytes = new TextEncoder().encode(input);
  const signature = await crypto.subtle.sign("Ed25519", PAIR.privateKey, bytes);
  return `#${input}.${Buffer.from(signature).toString("base64url")}`;
}

/** The answer that holds the keys of the organisation, of which one is `kid`. */
function keys(kid = "K1"): Answer<ReportKeySet> {
  const key = { kty: "OKP", crv: "Ed25519", alg: "Ed25519", use: "sig" };
  const published = [
    { ...key, kid: "K0", x: "A".repeat(43) },
    { ...key, kid, x },
  ];
  const value = { organization_name: NAME, keys: published };
  return { ok: true, status: 200, value } as Answer<ReportKeySet>;
}

afterEach(() => {
  vi.restoreAllMocks();
});

/** platform/score-reports#Genuine report of a deleted examination */
test("a statement that the organisation signed is given with its name", async () => {
  const asked: string[] = [];
  const found = await notFound(
    NUMBER,
    await signed(PAYLOAD),
    (organization) => {
      asked.push(organization);
      return Promise.resolve(keys());
    },
  );
  expect(found?.report).toEqual({
    ...PAYLOAD,
    state: "issued",
    organization_name: NAME,
  });
  expect(found?.said("en")).toContain("signed one with it");
  expect(found?.said("id")).toContain("pernah menandatanganinya");
  expect(asked).toEqual([ORGANIZATION]);
});

/** platform/score-reports#Changed statement of a deleted examination */
test("a statement with another score than the one signed is not the organisation's", async () => {
  const [header, , signature] = (await signed(PAYLOAD)).split(".");
  const outcomes = [{ identifier: "SCORE", value: 482, maximum: 550 }];
  const forged = `${header ?? ""}.${part({ ...PAYLOAD, outcomes })}.${signature ?? ""}`;
  const found = await notFound(NUMBER, forged, () => Promise.resolve(keys()));
  expect(found?.report).toBeUndefined();
  expect(found?.said("en")).toContain(`${NAME} did not sign`);
  expect(found?.said("id")).toContain(`tidak ditandatangani oleh ${NAME}`);
});

/** platform/score-reports#Report under a key revoked since */
test("a statement under a key that is not published is called neither genuine nor false", async () => {
  const statement = await signed(PAYLOAD);
  const found = await notFound(NUMBER, statement, () =>
    Promise.resolve(keys("K2")),
  );
  expect(found?.report).toBeUndefined();
  expect(found?.said("en")).toContain("neither that the report is genuine");
  expect(found?.said("id")).toContain("asli ataupun palsu");
});

/** platform/score-reports#Code of another report */
test("a statement of another number, or cut off, says nothing, and asks for no keys", async () => {
  const statement = await signed(PAYLOAD);
  const refused = () => Promise.reject(new Error("the keys are asked for"));
  for (const [number, held] of [
    ["AAAAAAAAAAAAAAAA", statement],
    [NUMBER, statement.slice(0, -4)],
    [NUMBER, statement.slice(0, 60)],
    [NUMBER, await signed(null)],
    [NUMBER, "#scores"],
    [NUMBER, ""],
  ] as const) {
    const found = await notFound(number, held, refused);
    expect(found?.kind, held).toBe("unknown");
    expect(found?.said("en")).toBe(NOT_FOUND_STRINGS.en.unknown);
  }
});

/** platform/score-reports#Organisation that is gone */
test("a statement says nothing where its organisation is gone, and is not decided where the keys are not read", async () => {
  const statement = await signed(PAYLOAD);
  const answered = (status: number) =>
    notFound(NUMBER, statement, () =>
      Promise.resolve({ ok: false, status } as Answer<ReportKeySet>),
    );
  expect((await answered(404))?.kind).toBe("unknown");
  expect(await answered(503)).toBeUndefined();
});

test("a browser without Ed25519 says nothing of a statement", async () => {
  const statement = await signed(PAYLOAD);
  vi.spyOn(crypto.subtle, "importKey").mockRejectedValue(
    new DOMException("Unrecognized name.", "NotSupportedError"),
  );
  const found = await notFound(NUMBER, statement, () =>
    Promise.resolve(keys()),
  );
  expect(found?.kind).toBe("unknown");
});
