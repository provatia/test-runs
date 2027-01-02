import { whenShown } from "@provatia/browser-testing/shadow-roots";
import { ENGLISH as PLAYER } from "@provatia/player-components/locales";
import { expect, test } from "vitest";
import { userEvent } from "vitest/browser";

import { TakenResponseScreen } from "../../../../src/screens/examinations/marking/taken-response.tsx";
import { AttemptResult } from "../../../../src/screens/examinations/results/attempt-result.tsx";
import { CorrectionScreen } from "../../../../src/screens/examinations/results/correction.tsx";
import { answerRequests, showScreen } from "../../../support.tsx";

/** A question whose answer is a drawing on a canvas of 300 by 200 pixels. */
const ANSWERED = {
  id: "rsp_1",
  reservation_ends_at: null,
  key: "ORBIT",
  title: "Orbit",
  kernel_url: "https://kernel.example/",
  markup: `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="orbit" title="Orbit" time-dependent="false">
    <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>
    <qti-item-body>
      <qti-drawing-interaction response-identifier="RESPONSE"><img src="orbit.png" alt="Mars" width="300" height="200"/></qti-drawing-interaction>
    </qti-item-body>
  </qti-assessment-item>`,
  stimuli: [],
  responses: {
    RESPONSE: {
      base: { file: { id: "fil_1", mime: "image/png", name: "orbit.png" } },
    },
  },
  outcomes: [],
};

/** The result that holds it, and the marks of its response. */
const RESULT = {
  attempt: "att_1",
  status: "final",
  examination: "exm_1",
  examination_title: "Astronomy",
  name: "Budi Santoso",
  reference: "2027-0042",
  attempts: [{ attempt: "att_1", number: 1, ranked: false }],
  cancellable: false,
  completed_at: "2027-02-01T09:00:00Z",
  terminated: false,
  withdrawn: false,
  withdrawals: [],
  terminations: [],
  engine_outcomes: [],
  sections_cut_short: [],
  revisions: [],
  outcomes: [],
  candidate_outcomes: [],
  items: [
    {
      key: "ORBIT",
      number: 1,
      opened: true,
      title: "Orbit",
      response: "rsp_1",
      outcomes: {},
      duration: 40,
    },
  ],
  response: "rsp_1",
  state: "settled",
  marks: [],
  corrections: [],
};

/** A PNG file of 300 by 200 pixels with a point at its centre. */
async function drawing(): Promise<Blob> {
  const canvas = new OffscreenCanvas(300, 200);
  canvas.getContext("2d")?.fillRect(145, 95, 10, 10);
  return canvas.convertToBlob({ type: "image/png" });
}

/** platform/staff-interface/results#Drawing marked */
/** platform/staff-interface/results#Drawing on a result */
/** platform/staff-interface/results#Drawing whose score is corrected */
test.for([
  [
    "marks an answer",
    <TakenResponseScreen examination="exm_1" item="ORBIT" response="rsp_1" />,
    "/v1/responses/rsp_1/files/fil_1",
  ],
  [
    "reads a result",
    <AttemptResult
      examination="exm_1"
      id="att_1"
      scopes={["results:read", "content:read"]}
    />,
    "/v1/attempts/att_1/files/fil_1",
  ],
  [
    "corrects a score",
    <CorrectionScreen examination="exm_1" attempt="att_1" response="rsp_1" />,
    "/v1/attempts/att_1/files/fil_1",
  ],
] as const)(
  "whoever %s is told that a drawing does not load, and sees it as the candidate drew it once it does",
  async ([, screen, file]) => {
    const drawn = await drawing();
    let isLost = true;
    answerRequests((path) =>
      path === file
        ? new Response(drawn, { status: isLost ? 500 : 200 })
        : path.includes("/items/") || path === "/v1/responses/rsp_1"
          ? ANSWERED
          : path.endsWith("/result") || path.endsWith("/marks")
            ? RESULT
            : { data: [], items: [] },
    );
    const { host } = showScreen(screen);
    if (screen.type === AttemptResult) {
      await userEvent.click(await whenShown(host, "summary"));
    }
    const question = await whenShown(host, "provatia-drawing-interaction");
    const notice = await whenShown(question, '[role="alert"]');
    expect(notice.textContent).toContain(PLAYER.strings.item.unloaded);

    isLost = false;
    await userEvent.click(await whenShown(notice, "button"));
    const canvas = question.shadowRoot?.querySelector("canvas");
    await expect
      .poll(() => canvas?.getContext("2d")?.getImageData(150, 100, 1, 1).data)
      .toEqual(new Uint8ClampedArray([0, 0, 0, 255]));
  },
);
