/**
 * A staff session of a suite, signed in through the API, with which a test
 * makes the requests of the staff that the pages it tests do not, as a
 * suite of the candidate pages prepares an examination. The setup signs in
 * once and gives the tests the session through the environment.
 */
import { requiredEnvironmentVariable } from "@provatia/kernel-testing/environment";
import type { ImportedPackage } from "@provatia/platform-client";

import { codeAfter } from "./authenticator.ts";
import { fetchWithTimeout } from "./requests.ts";
import { type Enrolled, PASSWORD } from "./staff-members.ts";

/** The variable that holds the staff session's cookie. */
const SESSION_VARIABLE = "PROVATIA_TEST_STAFF_SESSION";

/** The variable that holds when it was signed in, in milliseconds. */
const SIGNED_IN_VARIABLE = "PROVATIA_TEST_STAFF_SIGNED_IN";

/**
 * How long a staff session may add, reset, and change staff members after its
 * sign-in: half of the 10 minutes after which the platform asks who the staff
 * member is, so that a test that begins within it ends before them.
 */
const FRESH_MILLISECONDS = 5 * 60_000;

/** The name of the staff session's cookie. */
const COOKIE_NAME = "__Host-provatia-staff-session";

/** The public URL the platform serves its pages at. */
function publicUrl(): string {
  return requiredEnvironmentVariable(
    "PROVATIA_PLATFORM_PUBLIC_URL",
    "the public URL the setup started the platform with",
  );
}

/**
 * The cookie of the staff session `enrolled` starts at the platform of
 * `origin`, with the code of a time step after the enrolment's.
 */
export async function staffSessionCookie(
  origin: string,
  enrolled: Enrolled,
): Promise<string> {
  const { code } = await codeAfter(enrolled.key, enrolled.step);
  const response = await fetchWithTimeout(new URL("/v1/sign-in", origin), {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      email_address: enrolled.emailAddress,
      password: PASSWORD,
      code,
    }),
  });
  const cookie = response.headers
    .getSetCookie()
    .map((header) => header.split(";")[0] ?? "")
    .find((pair) => pair.startsWith(`${COOKIE_NAME}=`));
  if (!response.ok || cookie === undefined) {
    throw new Error(`the sign-in was refused: ${await response.text()}`);
  }
  return cookie;
}

/** Signs `enrolled` in, and gives the tests the staff session. */
export async function signInForTests(enrolled: Enrolled): Promise<void> {
  process.env[SESSION_VARIABLE] = await staffSessionCookie(
    publicUrl(),
    enrolled,
  );
  process.env[SIGNED_IN_VARIABLE] = String(Date.now());
}

/**
 * Signs the staff member `enroll` gives in for the tests of this worker once
 * the sign-in before is no longer fresh. Nobody confirms who they are
 * instead, which would end the staff session of the other workers.
 */
export async function keepSignInFresh(
  enroll: () => Promise<Enrolled>,
): Promise<void> {
  const signedIn = Number(process.env[SIGNED_IN_VARIABLE] ?? 0);
  if (Date.now() - signedIn > FRESH_MILLISECONDS) {
    await signInForTests(await enroll());
  }
}

/** The cookie of the staff session the setup signed in, its name and value. */
export function testStaffSession(): string {
  return requiredEnvironmentVariable(
    SESSION_VARIABLE,
    "the staff session the setup signed in",
  );
}

/** A cookie as Playwright's `BrowserContext.addCookies` takes it. */
interface BrowserCookie {
  readonly name: string;
  readonly value: string;
  readonly url: string;
  readonly secure: true;
  readonly httpOnly: true;
  readonly sameSite: "Strict";
}

/**
 * The staff session of `cookie`, its name and value, the one the setup
 * signed in unless given, as a cookie to give a browser. A cookie of a
 * `__Host-` name is given for an `https` address; the browser sends it to
 * the loopback interface over `http` as well.
 */
export function staffSessionForBrowser(
  cookie = testStaffSession(),
): BrowserCookie {
  const [name = "", value = ""] = cookie.split("=");
  return {
    name,
    value,
    url: `https://${new URL(publicUrl()).hostname}/`,
    secure: true,
    httpOnly: true,
    sameSite: "Strict",
  };
}

/** A method of a request of the staff. */
type StaffMethod = "DELETE" | "GET" | "PATCH" | "POST";

/** The body of a request, as it is sent. */
interface SentBody {
  readonly contentType: string;
  readonly content: string | Uint8Array<ArrayBuffer>;
}

/** The JSON `body` of a request of `method`, a merge patch for a `PATCH`. */
function jsonBody(method: StaffMethod, body: unknown): SentBody | undefined {
  return body === undefined
    ? undefined
    : {
        contentType:
          method === "PATCH"
            ? "application/merge-patch+json"
            : "application/json",
        content: JSON.stringify(body),
      };
}

/**
 * The JSON answer to `method` on `path`, with `body`, from the client the
 * headers `client` name; throws when it is refused.
 */
async function send<Value>(
  client: Readonly<Record<string, string>>,
  method: StaffMethod,
  path: string,
  body?: SentBody,
): Promise<Value> {
  const url = new URL(path, publicUrl());
  // A change is made on the resource as it is read now.
  const tag =
    method === "PATCH"
      ? (await fetchWithTimeout(url, { headers: client })).headers.get("etag")
      : null;
  const response = await fetchWithTimeout(url, {
    method,
    headers: {
      ...client,
      ...(body === undefined ? {} : { "content-type": body.contentType }),
      ...(tag === null ? {} : { "if-match": tag }),
    },
    body: body?.content ?? null,
  });
  if (!response.ok) {
    throw new Error(`${method} ${path} was refused: ${await response.text()}`);
  }
  const isJson = response.headers.get("content-type")?.endsWith("json");
  return (isJson === true ? await response.json() : undefined) as Value;
}

/** The headers that name the staff session the setup signed in. */
function staffSession(): Readonly<Record<string, string>> {
  return { cookie: testStaffSession(), origin: new URL(publicUrl()).origin };
}

/**
 * The JSON answer to the staff session's `method` on `path`, with the JSON
 * `body` if given, a merge patch for a `PATCH` made on the resource as a
 * `GET` reads it first, or nothing for an answer that is no JSON; throws
 * when it is refused.
 */
export function asStaff<Value>(
  method: StaffMethod,
  path: string,
  body?: unknown,
): Promise<Value> {
  return send(staffSession(), method, path, jsonBody(method, body));
}

/**
 * The same of the platform credential of `secret`, for a test that needs
 * another actor than the staff session.
 */
export function asCredential<Value>(
  secret: string,
  method: StaffMethod,
  path: string,
  body?: unknown,
): Promise<Value> {
  return send(
    { authorization: `Bearer ${secret}` },
    method,
    path,
    jsonBody(method, body),
  );
}

/**
 * What the import of the content package `archive` stored, its content new
 * versions of what has the same names.
 */
export function importPackage(
  archive: Uint8Array<ArrayBuffer>,
): Promise<ImportedPackage> {
  return send(staffSession(), "POST", "/v1/packages?new_versions=true", {
    contentType: "application/zip",
    content: archive,
  });
}
