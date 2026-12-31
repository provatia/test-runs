/**
 * A player placed in the page, the requests the page sends, the text the
 * player shows, and a client of the candidate API for its attempt.
 */
import {
  allThroughShadowRoots,
  findThroughShadowRoots,
  whenShown,
} from "@provatia/browser-testing/shadow-roots";
import {
  CandidateClient,
  type ItemKey,
  type SaveId,
} from "@provatia/kernel-client";
import {
  type Opening,
  startAttemptOf,
} from "@provatia/kernel-testing/management";
import type { TestPackage } from "@provatia/kernel-testing/test-packages";
import { expect, inject, onTestFinished, vi } from "vitest";

import { PlayerFailedEvent, type ProvatiaPlayer } from "../../src/index.ts";

/** A request the page sent. */
export interface SentRequest {
  readonly method: string;
  readonly url: string;
  readonly signal: AbortSignal | undefined;
}

/**
 * A player of the attempt `candidateSessionToken` is for, placed in
 * `parent` until the test finishes.
 */
export function placePlayer(
  candidateSessionToken: string,
  parent: ParentNode = document.body,
): ProvatiaPlayer {
  const element = document.createElement("provatia-player");
  element.setAttribute("base-url", inject("kernel"));
  element.setAttribute("token", candidateSessionToken);
  parent.append(element);
  onTestFinished(() => element.remove());
  return element;
}

/**
 * A player of an attempt of the test of `testPackage` that `opening` sets
 * apart, placed in the page until the test finishes.
 */
export async function openPlayer(
  testPackage: TestPackage,
  opening: Opening = {},
): Promise<ProvatiaPlayer> {
  const { candidateSessionToken } = await startAttemptOf(testPackage, opening);
  return placePlayer(candidateSessionToken);
}

/**
 * Chooses `names` in "Display" in the player `element`, once it offers it, and
 * leaves it open.
 */
export async function chooseDisplay(
  element: ProvatiaPlayer,
  ...names: readonly string[]
): Promise<void> {
  const display = await whenShown(element, "provatia-display");
  (await whenShown(display, '[part="open"]')).click();
  await whenShown(display, "fieldset");
  for (const name of names) {
    const option = [
      ...(display.shadowRoot?.querySelectorAll("label") ?? []),
    ].find(({ textContent }) => textContent.trim().endsWith(name));
    if (option === undefined) {
      throw new Error(`"Display" does not offer ${name}`);
    }
    option.click();
    // The control passes on all that it shows, which the next frame shows.
    await new Promise(requestAnimationFrame);
  }
}

/**
 * A client of the candidate API of the attempt `candidateSessionToken` is
 * for, to read what the kernel recorded apart from the player.
 */
export function candidateClient(
  candidateSessionToken: string,
): Promise<CandidateClient> {
  return CandidateClient.connect({
    baseUrl: inject("kernel"),
    candidateSessionToken,
  });
}

/**
 * Moves the candidate of `candidateSessionToken` to the item `item`
 * through the candidate API, before a player opens the attempt.
 */
export async function moveTo(
  candidateSessionToken: string,
  item: string,
): Promise<void> {
  const client = await candidateClient(candidateSessionToken);
  const { item: from } = await client.item();
  await client.move({
    save: crypto.randomUUID() as SaveId,
    from,
    move: "item",
    item: item as ItemKey,
  });
}

/** The field of the comment that `element` shows, once shown. */
export async function commentField(
  element: HTMLElement,
): Promise<HTMLTextAreaElement> {
  const comment = await whenShown(element, "provatia-comment");
  return (await whenShown(comment, '[part="field"]')) as HTMLTextAreaElement;
}

/**
 * The text `element` shows of the first element `selector` finds in it,
 * through shadow roots, with each run of whitespace read as one space.
 */
export function textOf(
  element: HTMLElement,
  selector: string,
): string | undefined {
  return findThroughShadowRoots(element, selector)
    ?.textContent.replace(/\s+/g, " ")
    .trim();
}

/** All that the shadow roots of `element` hold, markup and values. */
export function held(element: HTMLElement): string {
  return allThroughShadowRoots(element.shadowRoot ?? element, "*")
    .map(
      (part) =>
        `${part.shadowRoot?.innerHTML ?? ""}${part instanceof HTMLTextAreaElement ? part.value : ""}`,
    )
    .concat(element.shadowRoot?.innerHTML ?? "")
    .join("\n");
}

/**
 * Waits until the recording interaction of `element`, which records for 45
 * seconds, has done so for one. A recorder stopped as it starts hands nothing
 * over.
 */
export async function recordASecond(element: HTMLElement): Promise<void> {
  const interaction = await whenShown(
    element,
    "provatia-recording-interaction",
  );
  await expect
    .poll(() => textOf(interaction, '[role="timer"]'))
    .toMatch(/^Recording left 0:4[0-4]$/);
}

/**
 * Asks for the page that comes before the end in `element`, as a candidate
 * does from the list of questions, or where there is none from the
 * navigation.
 */
export async function askForCheck(element: HTMLElement): Promise<void> {
  const navigation = await whenShown(element, "nav");
  // A move under way takes no other.
  await expect
    .poll(() => navigation.querySelector('[aria-disabled="true"]'))
    .toBeNull();
  const progress = findThroughShadowRoots(element, '[part="place"]');
  progress?.click();
  const check = await whenShown(
    progress === undefined ? navigation : element,
    'button[part="check"], nav [part="end-test"]',
  );
  check.click();
}

/**
 * Opens the page that comes before the end in `element`, as a candidate does
 * from the list of questions, or where there is none from the navigation, and
 * returns it.
 */
export async function checkAnswers(element: HTMLElement): Promise<HTMLElement> {
  await askForCheck(element);
  const page = await whenShown(element, '[part="check"] provatia-answer-check');
  await expect.poll(() => page.checkVisibility()).toBe(true);
  return page;
}

/** Ends the attempt `element` shows, from the page that comes before it. */
export async function endTest(element: HTMLElement): Promise<void> {
  const page = await checkAnswers(element);
  (await whenShown(page, '[part="end-test"]')).click();
}

/** The errors of which `element` tells its host from now on. */
export function failuresOf(element: HTMLElement): readonly Error[] {
  const failures: Error[] = [];
  element.addEventListener(PlayerFailedEvent.type, ({ error }) => {
    failures.push(error);
  });
  return failures;
}

/** The notices `element` shows. */
export function noticesOf(element: HTMLElement): string[] {
  return allThroughShadowRoots(
    element.shadowRoot ?? element,
    "[data-notice]",
  ).map((notice) => notice.textContent.replace(/\s+/g, " ").trim());
}

/** The request `input` and `init` of `fetch` describe. */
function sentRequest(
  input: RequestInfo | URL,
  init: RequestInit | undefined,
): SentRequest {
  return {
    method: init?.method ?? "GET",
    url: input instanceof Request ? input.url : input.toString(),
    signal: init?.signal ?? undefined,
  };
}

/** The locales whose modules the page has requested, by file name. */
export function requestedLocales(): string[] {
  return performance
    .getEntriesByType("resource")
    .map(({ name }) => /\/locales\/(english|indonesian)\./.exec(name)?.[1])
    .filter((locale) => locale !== undefined);
}

/**
 * Has `answer` answer each request of the page that `intercepts` matches
 * until the test finishes, given what sends it to the kernel, and the
 * request; the other requests reach the kernel. A test calls it once.
 */
export function interceptRequests(
  intercepts: (request: SentRequest) => boolean,
  answer: (
    send: () => Promise<Response>,
    request: SentRequest,
  ) => Promise<Response>,
): void {
  const send = window.fetch.bind(window);
  const fetching = vi
    .spyOn(window, "fetch")
    .mockImplementation((input, init) => {
      const request = sentRequest(input, init);
      return intercepts(request)
        ? answer(() => send(input, init), request)
        : send(input, init);
    });
  onTestFinished(() => fetching.mockRestore());
}

/** Whether a request asks for the item on screen. */
export function isForItem({ method, url }: SentRequest): boolean {
  return method === "GET" && url.endsWith("/item");
}

/**
 * Records the requests the page sends until the test finishes; the
 * returned function lists those sent so far.
 */
export function recordRequests(): () => SentRequest[] {
  const fetching = vi.spyOn(window, "fetch");
  onTestFinished(() => fetching.mockRestore());
  return () =>
    fetching.mock.calls.map(([input, init]) => sentRequest(input, init));
}
