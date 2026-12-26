import { startAttemptOf } from "@provatia/kernel-testing/management";
import { PLANETS } from "@provatia/kernel-testing/test-packages";
import { eventWithinWait } from "@provatia/kernel-testing/waits";
import { expect, inject, onTestFinished, test } from "vitest";

import { CandidateClient } from "../../src/index.ts";

/** The asset URLs of the first item of the planets test. */
async function assetUrls(): Promise<{ image: URL; stylesheet: URL }> {
  const { candidateSessionToken } = await startAttemptOf(PLANETS);
  const client = await CandidateClient.connect({
    baseUrl: inject("kernel"),
    candidateSessionToken,
  });
  const { markup = "" } = await client.item();
  const item = new DOMParser().parseFromString(markup, "application/xml");
  // The markup's asset URLs are path-absolute, resolved against the
  // kernel's origin.
  const url = (selector: string, attribute: string) =>
    new URL(
      item.querySelector(selector)?.getAttribute(attribute) ?? "",
      inject("kernel"),
    );
  return {
    image: url("img", "src"),
    stylesheet: url("qti-stylesheet", "href"),
  };
}

/**
 * Whether `element` loads, or fails to, within the wait of
 * `@provatia/kernel-testing/waits`.
 */
function loads(element: HTMLImageElement | HTMLLinkElement): Promise<boolean> {
  return eventWithinWait(`the load of ${element.tagName}`, (occurred) => {
    const load = () => occurred(true);
    const error = () => occurred(false);
    element.addEventListener("load", load);
    element.addEventListener("error", error);
    return () => {
      element.removeEventListener("load", load);
      element.removeEventListener("error", error);
    };
  });
}

/** Adds `element` to `parent` until the test finishes. */
function addForTest(parent: HTMLElement, element: HTMLElement): void {
  parent.append(element);
  onTestFinished(() => element.remove());
}

/** Loads `url` as an image of the page, which sends no credential. */
async function loadImage(url: URL): Promise<HTMLImageElement> {
  const image = document.createElement("img");
  const loading = loads(image);
  image.src = url.href;
  addForTest(document.body, image);
  expect(await loading).toBe(true);
  return image;
}

/** kernel/candidate-session#Image in an item */
test("an item's image loads on a page of another origin without an authorisation header", async () => {
  const { image } = await assetUrls();
  expect(image.origin).not.toBe(window.location.origin);
  const element = await loadImage(image);
  expect(element.naturalWidth).toBeGreaterThan(0);
});

/** kernel/candidate-session#Stylesheet referring to an image */
test("an image a stylesheet refers to by a relative path loads from the URL the reference resolves to", async () => {
  const { stylesheet } = await assetUrls();
  const link = document.createElement("link");
  const loading = loads(link);
  link.rel = "stylesheet";
  link.href = stylesheet.href;
  addForTest(document.head, link);
  expect(await loading).toBe(true);
  const backdrop = document.createElement("div");
  backdrop.className = "backdrop";
  addForTest(document.body, backdrop);
  const resolved = /^url\("(.+)"\)$/.exec(
    getComputedStyle(backdrop).backgroundImage,
  )?.[1];
  expect(resolved).toBe(new URL("../images/starfield.png", stylesheet).href);
  const image = await loadImage(new URL(resolved ?? ""));
  expect(image.naturalWidth).toBeGreaterThan(0);
});

/** kernel/candidate-session#Asset read by script from another origin */
test("a script on a page of another origin reads an asset", async () => {
  const { image } = await assetUrls();
  const response = await fetch(image, { mode: "cors" });
  // A cross-origin response the kernel did not allow the page to read
  // would have failed the fetch.
  expect(response.type).toBe("cors");
  expect(response.status).toBe(200);
  expect(response.headers.get("content-type")).toBe("image/png");
  expect((await response.arrayBuffer()).byteLength).toBeGreaterThan(0);
});
