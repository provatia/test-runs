/**
 * Each test of the player against a kernel records the ways out of the page
 * the player offers in every state it shows, and expects none but a file it
 * saves (`specs/platform/safe-exam-browser` "No link out of the attempt").
 */
import {
  recordedWaysOut,
  recordWaysOut,
  waysOutOf,
} from "@provatia/browser-testing/ways-out";
import { afterEach, expect } from "vitest";

recordWaysOut();

afterEach(() => {
  expect(
    waysOutOf(recordedWaysOut(), [`blob:${window.location.origin}/`]),
  ).toEqual([]);
});
