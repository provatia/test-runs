/**
 * The bridge `qtiCustomInteractionContext` across the frame's boundary: the
 * interaction a module registers, constructed with what section 3.7.12.7.1
 * of the QTI 3 Best Practices and Implementation Guide lists, which the
 * first test module reports.
 */
import {
  type Report,
  reportCount,
  reportsUntil,
} from "@provatia/browser-testing/api-reports";
import { nextEvent } from "@provatia/browser-testing/events";
import type { ResponseId } from "@provatia/kernel-client";
import { beforeAll, expect, test } from "vitest";
import { commands } from "vitest/browser";

import {
  InteractionConstructionError,
  RenderingFailedEvent,
  ResponseChangedEvent,
} from "../../src/index.ts";
import { ASSETS_PATH } from "./origins.ts";
import {
  itemMarkup,
  moduleUrl,
  placePortableItem,
  portableInteraction,
} from "./placed-interaction.ts";

const RESPONSE = "RESPONSE" as ResponseId;

/**
 * What the first test module reports getInstance received, the first time
 * after its first `count` reports.
 */
async function receivedAfter(count: number): Promise<Report["received"]> {
  return (await reportsUntil(count, "getInstance")).find(
    (report) => report.method === "getInstance",
  )?.received;
}

beforeAll(async () => {
  await commands.standIn();
  await commands.recordApiReports();
});

/**
 * player/portable-custom-interactions#Template and context variables passed
 */
test("the interaction is constructed with its markup, properties, variables, bound value, identifier, status, and state", async () => {
  const state = JSON.stringify({
    text: "Phobos",
    report: { received: {}, calls: [] },
  });
  const count = await reportCount();
  const item = placePortableItem(
    itemMarkup(
      "api",
      'data-validity-message="Name a moon"',
      '<p>Name a moon of Mars.</p><template><span class="hint">Deimos is the smaller</span></template>',
    ),
    portableInteraction("api", {
      properties: { validityMessage: "Name a moon" },
      template_variables: { N: { base: { integer: 4 } } },
      context_variables: { REGION: { base: { string: "EU" } } },
    }),
  );
  item.responses = {
    [RESPONSE]: { base: { string: "Phobos" } },
  };
  item.states = { [RESPONSE]: state };
  await item.updateComplete;
  expect(await receivedAfter(count)).toEqual({
    markup:
      '<p>Name a moon of Mars.</p><template><span class="hint">Deimos is the smaller</span></template>',
    properties: { validityMessage: "Name a moon" },
    templateVariables: { N: { base: { integer: 4 } } },
    contextVariables: { REGION: { base: { string: "EU" } } },
    boundTo: { base: { string: "Phobos" } },
    responseIdentifier: "RESPONSE",
    status: "interacting",
    state,
  });
});

test("an interaction whose response is not recorded is bound to NULL and given no state", async () => {
  const count = await reportCount();
  const item = placePortableItem(itemMarkup("api"), portableInteraction("api"));
  await item.updateComplete;
  const received = await receivedAfter(count);
  expect(received).toMatchObject({ boundTo: { base: null } });
  expect(received).not.toHaveProperty("state");
});

test("an interaction of a type its modules do not register is reported as not constructed", async () => {
  const item = placePortableItem(
    itemMarkup("api").replace(
      "urn:fdc:provatia.com:2026:pci:api",
      "urn:fdc:provatia.com:2026:pci:unregistered",
    ),
    portableInteraction("api"),
  );
  const reported = nextEvent<RenderingFailedEvent>(
    item,
    RenderingFailedEvent.type,
  );
  await expect(item.updateComplete).rejects.toThrow(
    InteractionConstructionError,
  );
  expect((await reported).error).toBeInstanceOf(InteractionConstructionError);
});

test("a module no location of which delivers it is reported as not constructed", async () => {
  const item = placePortableItem(
    itemMarkup("api"),
    portableInteraction("api", {
      modules: {
        api: { primary: moduleUrl(`${ASSETS_PATH}modules/absent.js`) },
      },
    }),
  );
  await expect(item.updateComplete).rejects.toThrow(
    InteractionConstructionError,
  );
});

/**
 * player/portable-custom-interactions#Answer changed by another page
 */
test("an interaction given another response than its own is constructed again with it, and reports its old one no more", async () => {
  const state = (text: string) =>
    JSON.stringify({ text, report: { received: {}, calls: [] } });
  const count = await reportCount();
  const item = placePortableItem(itemMarkup("api"), portableInteraction("api"));
  item.responses = { [RESPONSE]: { base: { string: "Phobos" } } };
  item.states = { [RESPONSE]: state("Phobos") };
  await item.updateComplete;
  await reportsUntil(count, "getInstance");
  const reported: unknown[] = [];
  item.addEventListener(ResponseChangedEvent.type, (event) => {
    reported.push(event.value);
  });
  const later = await reportCount();
  item.responses = { [RESPONSE]: { base: { string: "Deimos" } } };
  item.states = { [RESPONSE]: state("Deimos") };
  await item.updateComplete;
  await item.readResponses();
  expect(reported).toEqual([]);
  expect(await receivedAfter(later)).toMatchObject({
    boundTo: { base: { string: "Deimos" } },
    state: state("Deimos"),
  });
});
