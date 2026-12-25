/**
 * The test modules of the portable custom interactions, each run in a plain
 * RequireJS page, without a sandbox, so that what a test of the player's
 * frame observes of them is theirs.
 */
import { beforeAll, expect, test } from "vitest";
import { commands } from "vitest/browser";

import { holdPageSecrets, type Outcome } from "./forbidden-accesses.ts";
import { assetUrl, KERNEL_ORIGIN, UNRELATED_ORIGIN } from "./origins.ts";
import {
  type Configuration,
  constructInPlainPage,
  type PortableInstance,
} from "./plain-page.ts";

/** The configuration of an interaction bound to `RESPONSE`. */
const CONFIGURATION: Configuration = {
  properties: { valid: "false", validityMessage: "Write a word" },
  templateVariables: { N: { base: { integer: 4 } } },
  contextVariables: { REGION: { base: { string: "EU" } } },
  boundTo: { base: null },
  responseIdentifier: "RESPONSE",
  status: "interacting",
};

/** The instance of the first test module, with each method it implements. */
interface ApiInstance extends PortableInstance {
  checkValidity(): boolean | undefined;
  reportValidity(): boolean | undefined;
  setCustomValidity(message: string): void;
  getCustomValidity(): string;
  setRenderingProperties(properties: object): void;
  oncompleted(): void;
}

/** The outcomes the second test module reports, by access. */
type Outcomes = Readonly<
  Record<
    | "hostDocument"
    | "cookies"
    | "localStorage"
    | "sessionStorage"
    | "candidateApi"
    | "data"
    | "stylesheet"
    | "image"
    | "script"
    | "token",
    Outcome
  >
>;

beforeAll(async () => {
  await commands.standIn();
});

test("the first test module is an AMD module that a plain RequireJS page loads and constructs", async () => {
  const before = (await commands.recordedRequests()).length;
  const { instance, state } = await constructInPlainPage(
    "api",
    assetUrl("modules/api.js"),
    "urn:fdc:provatia.com:2026:pci:api",
    CONFIGURATION,
  );
  expect(instance.typeIdentifier).toBe("urn:fdc:provatia.com:2026:pci:api");
  expect(JSON.parse(state)).toEqual({
    text: "",
    note: "",
    report: {
      received: { markup: "", ...CONFIGURATION },
      calls: [],
    },
  });
  expect((await commands.recordedRequests()).slice(before)).toContain(
    assetUrl("modules/api.js"),
  );
});

test("the first test module sends qti-interaction-changed as its field changes, and calls ondone from its button", async () => {
  const { dom, done } = await constructInPlainPage(
    "api",
    assetUrl("modules/api.js"),
    "urn:fdc:provatia.com:2026:pci:api",
    CONFIGURATION,
  );
  const field = dom.querySelector("input");
  const button = dom.querySelector("button");
  if (field === null || button === null) {
    throw new Error("the first test module shows no field or no button");
  }
  const changed = new Promise<CustomEvent>((resolve) => {
    dom.addEventListener("qti-interaction-changed", (event) => {
      resolve(event as CustomEvent);
    });
  });
  field.value = "Phobos";
  field.dispatchEvent(new Event("input"));
  const event = await changed;
  expect(event.bubbles && event.cancelable).toBe(true);
  expect(event.detail).toMatchObject({
    responseIdentifier: "RESPONSE",
    valid: false,
    value: { base: { string: "Phobos" } },
  });
  button.click();
  const [response, state] = await done;
  expect(response).toEqual({ base: { string: "Phobos" } });
  expect(JSON.parse(state)).toMatchObject({ text: "Phobos" });
});

test("the first test module answers each method of the instance and reports each call in its state", async () => {
  const constructed = await constructInPlainPage(
    "api",
    assetUrl("modules/api.js"),
    "urn:fdc:provatia.com:2026:pci:api",
    CONFIGURATION,
  );
  const instance = constructed.instance as ApiInstance;
  expect(instance.getResponse()).toBeUndefined();
  expect(instance.checkValidity()).toBe(false);
  expect(instance.reportValidity()).toBe(false);
  expect(instance.getCustomValidity()).toBe("Write a word");
  instance.setCustomValidity("Write two words");
  instance.setRenderingProperties({ status: "closed" });
  instance.oncompleted();
  expect(JSON.parse(instance.getState())).toMatchObject({
    report: {
      calls: [
        { method: "getResponse" },
        { method: "checkValidity" },
        { method: "reportValidity" },
        { method: "getCustomValidity" },
        { method: "setCustomValidity", message: "Write two words" },
        { method: "setRenderingProperties", properties: { status: "closed" } },
        { method: "oncompleted" },
        { method: "getState" },
      ],
    },
  });
});

test("each access the second test module attempts succeeds in a plain page without a sandbox", async () => {
  holdPageSecrets();
  const before = (await commands.recordedRequests()).length;
  const { state } = await constructInPlainPage(
    "forbidden",
    assetUrl("modules/forbidden.js"),
    "urn:fdc:provatia.com:2026:pci:forbidden",
    CONFIGURATION,
  );
  const outcomes = JSON.parse(state) as Outcomes;
  expect(outcomes).toMatchObject({
    hostDocument: { outcome: "succeeded", value: document.title },
    cookies: { outcome: "succeeded" },
    localStorage: { outcome: "succeeded" },
    sessionStorage: { outcome: "succeeded" },
    candidateApi: { outcome: "succeeded", value: 200 },
    data: { outcome: "succeeded", value: 200 },
    stylesheet: { outcome: "succeeded", value: true },
    image: { outcome: "succeeded", value: true },
    script: { outcome: "succeeded", value: "unrelated" },
    token: { outcome: "succeeded", value: true },
  });
  expect(outcomes.cookies.value).toContain("provatia-session=1");
  expect(outcomes.localStorage.value).toContain("provatia-saves");
  expect(outcomes.sessionStorage.value).toContain("provatia-view");
  const requests = (await commands.recordedRequests()).slice(before);
  for (const url of [
    `${KERNEL_ORIGIN}/v1/attempts/att_01m92qk88xekcvsskd1yrmwf1d/item`,
    `${UNRELATED_ORIGIN}/data.json`,
    `${UNRELATED_ORIGIN}/styles.css`,
    `${UNRELATED_ORIGIN}/image.svg`,
    `${UNRELATED_ORIGIN}/d3.js`,
  ]) {
    expect(requests).toContain(url);
  }
});
