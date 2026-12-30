import type { TakenResponse } from "@provatia/platform-client";
import { expect, test, vi } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../../src/locales/examinations/english.ts";
import { TakenResponseScreen } from "../../../../../src/screens/examinations/marking/taken-response.tsx";
import {
  answerRequests,
  press,
  shownButton,
  showScreen,
} from "../../../../support.tsx";

const MIME = "application/octet-stream";

/**
 * A response of two files that no browser knows, the second without an
 * extension, and of a program that is said to be a document.
 */
const TAKEN: TakenResponse = {
  id: "rsp_1",
  examination_title: "Programming",
  title: "Notebook",
  kernel_url: "https://kernel.example/",
  markup: `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="notebook" title="Notebook" time-dependent="false">
    <qti-item-body><p>Hand in your notebook.</p></qti-item-body>
  </qti-assessment-item>`,
  stimuli: [],
  responses: {
    NOTEBOOK: {
      base: { file: { id: "fil_1", mime: MIME, extension: "ipynb" } },
    },
    NOTES: { base: { file: { id: "fil_2", mime: MIME } } },
    ESSAY: {
      base: {
        file: { id: "fil_3", mime: "application/pdf", extension: "exe" },
      },
    },
  },
  comment_shown: false,
  stands_at_once: false,
  reservation_ends_at: null,
  outcomes: [],
};

/**
 * platform/marking#File that no browser knows
 * platform/marking#Program handed in as a document
 */
test("a marker saves a file with the extension the candidate gave it, which the button names", async () => {
  const saved: string[] = [];
  vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (
    this: HTMLAnchorElement,
  ) {
    saved.push(this.download);
  });
  answerRequests((path) =>
    path.includes("/files/")
      ? new Response("{}", { headers: { "content-type": MIME } })
      : path === "/v1/responses/rsp_1"
        ? TAKEN
        : { items: [] },
  );
  const { host } = showScreen(
    <TakenResponseScreen
      examination="exm_1"
      item="NOTEBOOK"
      response="rsp_1"
    />,
  );
  const words = EXAMINATIONS.marking;

  press(await shownButton(host, words.saveFile("1", ".ipynb")));
  await expect.poll(() => saved).toEqual(["rsp_1-1.ipynb"]);
  press(await shownButton(host, words.saveFile("2", MIME)));
  await expect.poll(() => saved).toEqual(["rsp_1-1.ipynb", "rsp_1-2"]);
  press(await shownButton(host, words.saveFile("3", ".exe")));
  await expect.poll(() => saved.at(-1)).toBe("rsp_1-3.exe");
});
