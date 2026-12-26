/**
 * Candidates who answer while an installation is upgraded or loses a server.
 * Run as
 * `node installation/test/answering-candidates.ts <port> <domain> <certificate file> <delivery> [away]`,
 * with the HTTPS port of the installation's proxy on this computer, and in
 * `PROVATIA_CREDENTIAL` an API credential that starts attempts and reads
 * results. It prints a line once each candidate has an answer acknowledged.
 * An answer refused is given again, as the player does. On SIGTERM each ends
 * their attempt, and it fails when an attempt holds another answer than the
 * one acknowledged last, or any was refused; with `away`, only when one was
 * refused by a service that was there, as the kernel refuses an answer that
 * follows one it has lost.
 */
import assert from "node:assert/strict";
import { once } from "node:events";
import { readFileSync } from "node:fs";
import type { IncomingMessage } from "node:http";
import { request } from "node:https";
import { text } from "node:stream/consumers";
import { setTimeout } from "node:timers/promises";

const CANDIDATES = 20;
const MILLISECONDS_BETWEEN_ANSWERS = 250;
const REQUEST_TIMEOUT_MILLISECONDS = 30_000;
const CHOICES = ["ChoiceA", "ChoiceB", "ChoiceC"];

const [port = "", domain = "", certificateFile = "", delivery = "", away] =
  process.argv.slice(2);
const credential = process.env["PROVATIA_CREDENTIAL"] ?? "";
assert(
  port && domain && certificateFile && delivery && credential,
  "the port, the domain, the certificate file, the delivery, and the credential are needed",
);
const ca = readFileSync(certificateFile);
const hostname = `kernel.${domain}`;

const refusals: string[] = [];
let stopping = false;
process.once("SIGTERM", () => {
  stopping = true;
});

/** The kernel's answer to a request on a connection of its own, which must succeed. */
async function ask<Answer>(
  method: "GET" | "POST",
  path: string,
  bearer: string,
  body?: unknown,
): Promise<Answer> {
  const asked = request({
    host: "127.0.0.1",
    port,
    servername: hostname,
    ca,
    agent: false,
    method,
    path,
    headers: {
      host: hostname,
      authorization: `Bearer ${bearer}`,
      ...(body === undefined ? {} : { "content-type": "application/json" }),
    },
    signal: AbortSignal.timeout(REQUEST_TIMEOUT_MILLISECONDS),
  });
  asked.end(body === undefined ? undefined : JSON.stringify(body));
  const [answer] = (await once(asked, "response")) as [IncomingMessage];
  const answered = await text(answer);
  const { statusCode = 0 } = answer;
  assert(
    statusCode >= 200 && statusCode < 300,
    `${method} ${path} was answered ${String(statusCode)}: ${answered.split("\n", 1)[0] ?? ""}`,
  );
  return JSON.parse(answered) as Answer;
}

interface Started {
  readonly attempt: { readonly id: string };
  readonly candidate_session_token: { readonly token: string };
}

interface Result {
  readonly items: readonly {
    readonly key: string;
    readonly responses: unknown;
  }[];
}

/**
 * Answers the first item of an attempt over and over until this process is
 * told to stop, calling `answering` after the first answer, and then ends the
 * attempt and returns how many answers it was given.
 */
async function answer(name: string, answering: () => void): Promise<number> {
  const { attempt, candidate_session_token } = await ask<Started>(
    "POST",
    `/v1/deliveries/${delivery}/attempts`,
    credential,
    { candidate: name },
  );
  const { token } = candidate_session_token;
  const path = `/v1/attempts/${attempt.id}`;
  await ask("GET", `${path}/item`, token);
  let revision = 0;
  let responses: unknown;
  while (!stopping || revision === 0) {
    const given = {
      RESPONSE: { base: { identifier: CHOICES[revision % CHOICES.length] } },
    };
    try {
      await ask("POST", `${path}/items/I1/responses`, token, {
        save: `save-${String(revision)}`,
        revision,
        responses: given,
      });
      responses = given;
      revision += 1;
      if (revision === 1) answering();
    } catch (refusal) {
      refusals.push(`${new Date().toISOString()} ${String(refusal)}`);
    }
    await setTimeout(MILLISECONDS_BETWEEN_ANSWERS);
  }
  await ask("POST", `${path}/end`, token);
  const { items } = await ask<Result>("GET", `${path}/result`, credential);
  assert.deepEqual(items.find(({ key }) => key === "I1")?.responses, responses);
  return revision;
}

let answered = 0;
const answers = await Promise.all(
  Array.from({ length: CANDIDATES }, (_, index) =>
    answer(`${away ?? "upgrade"}-${String(index)}`, () => {
      answered += 1;
      if (answered === CANDIDATES) {
        console.log("each candidate has an answer acknowledged");
      }
    }),
  ),
);
assert.deepEqual(
  away === undefined
    ? refusals
    : refusals.filter((refusal) => / was answered 4\d\d: /.test(refusal)),
  [],
  "an answer was refused",
);
console.log(
  `${String(CANDIDATES)} candidates gave ${String(answers.reduce((sum, count) => sum + count, 0))} answers, ${String(refusals.length)} refused and none lost`,
);
