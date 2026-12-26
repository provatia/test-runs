/**
 * A candidate of an examination of the examination package,
 * `content/examination`, through the assessment platform's candidate
 * endpoints and the kernel's candidate API: entering with an access code,
 * starting the attempt once admitted, and answering its items and ending
 * it.
 */
import { sendToKernel } from "@provatia/kernel-testing/requests";

import { fetchWithTimeout } from "./requests.ts";

/** The answer of the candidate endpoint `path`, with `token` if given. */
async function asCandidate(
  publicUrl: string,
  method: "GET" | "POST",
  path: string,
  { token, body }: { readonly token?: string; readonly body?: unknown } = {},
): Promise<Record<string, unknown>> {
  const headers = new Headers(
    body === undefined ? {} : { "content-type": "application/json" },
  );
  if (token !== undefined) {
    headers.set("authorization", `Bearer ${token}`);
  }
  const response = await fetchWithTimeout(new URL(path, publicUrl), {
    method,
    headers,
    body: body === undefined ? null : JSON.stringify(body),
  });
  if (!response.ok) {
    throw new Error(`${method} ${path} was refused: ${await response.text()}`);
  }
  return (await response.json()) as Record<string, unknown>;
}

/** The entry token of the candidate who enters `accessCode`. */
export async function enter(
  publicUrl: string,
  accessCode: string,
): Promise<string> {
  const entered = await asCandidate(publicUrl, "POST", "/v1/entry", {
    body: { access_code: accessCode },
  });
  return String(entered["entry_token"]);
}

/**
 * Starts the attempt of the admitted entry of `entryToken`, as its candidate
 * presses Start, or takes the one open: the access to it in the kernel.
 */
export async function start(
  publicUrl: string,
  entryToken: string,
): Promise<Record<string, unknown>> {
  return asCandidate(publicUrl, "POST", "/v1/entry/attempts", {
    token: entryToken,
  });
}

/** The response to the essay of the examination package, `ESSAY`. */
export const ESSAY = {
  ESSAY: { base: { string: "Iron oxide in its dust" } },
} as const;

/**
 * Uploads `file` as the response to the item `key` of the attempt whose
 * path is `attempt` in the kernel's candidate API, at `revision`.
 */
async function upload(
  kernel: string,
  token: string,
  attempt: string,
  key: string,
  revision: unknown,
  file: File,
): Promise<void> {
  const query = new URLSearchParams({
    response: "RESPONSE",
    save: `${key}-1`,
    revision: String(revision),
    name: file.name,
  });
  const path = `${attempt}/items/${key}/files?${query.toString()}`;
  const answer = await fetchWithTimeout(new URL(path, kernel), {
    method: "POST",
    headers: { authorization: `Bearer ${token}`, "content-type": file.type },
    body: await file.arrayBuffer(),
  });
  if (!answer.ok) {
    throw new Error(`POST ${path} was refused: ${await answer.text()}`);
  }
}

/**
 * The candidate of the admitted entry of `entryToken` starts the attempt, or
 * takes the one open, gives each item of `responses`, by its key, the value
 * of its response, or uploads the file given, and ends the attempt.
 */
export async function answerAndEnd(
  publicUrl: string,
  entryToken: string,
  responses: Readonly<Record<string, object>>,
): Promise<void> {
  const access = await start(publicUrl, entryToken);
  const kernel = String(access["kernel_url"]);
  const token = String(access["candidate_session_token"]);
  const attempt = `/v1/attempts/${String(access["attempt"])}`;
  for (const [key, response] of Object.entries(responses)) {
    let item = await sendToKernel(kernel, token, "GET", `${attempt}/item`);
    if (item["item"] !== key) {
      await sendToKernel(kernel, token, "POST", `${attempt}/moves`, {
        save: crypto.randomUUID(),
        from: item["item"],
        move: "item",
        item: key,
      });
      item = await sendToKernel(kernel, token, "GET", `${attempt}/item`);
    }
    if (response instanceof File) {
      await upload(kernel, token, attempt, key, item["revision"], response);
      continue;
    }
    await sendToKernel(
      kernel,
      token,
      "POST",
      `${attempt}/items/${key}/responses`,
      {
        save: `${key}-1`,
        revision: item["revision"],
        responses: { RESPONSE: response },
      },
    );
  }
  await sendToKernel(kernel, token, "POST", `${attempt}/end`);
}
