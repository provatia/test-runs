/**
 * Staff members of the suites in a browser: created by the operator's
 * command and enrolled through the API, for tests of screens that need a
 * staff member who can sign in.
 */
import { enrollmentCode } from "./authenticator.ts";
import { createAdministrator } from "./platform.ts";
import { fetchWithTimeout } from "./requests.ts";

/** The password every staff member of the suites sets. */
export const PASSWORD = "lima belas huruf saja";

/** A staff member enrolled in two-step verification. */
export interface Enrolled {
  readonly emailAddress: string;
  /** Their two-step verification key, in Base32. */
  readonly key: string;
  /**
   * The time step of the code that confirmed the enrolment; a sign-in
   * takes the code of a later one.
   */
  readonly step: number;
}

/**
 * The answer to the request with the sign-in link `link` to `path`, with
 * `body`; throws when it is refused.
 */
async function withLink(
  link: URL,
  path: string,
  body: unknown,
): Promise<Response> {
  const response = await fetchWithTimeout(new URL(path, link), {
    method: "POST",
    headers: {
      authorization: `Bearer ${link.hash.slice(1)}`,
      "content-type": "application/json",
    },
    body: JSON.stringify(body),
  });
  if (!response.ok) {
    throw new Error(
      `${path} refused the sign-in link: ${await response.text()}`,
    );
  }
  return response;
}

/**
 * Enrols the staff member `emailAddress` through their sign-in link `link`,
 * as the page of a sign-in link does: sets {@link PASSWORD}, and confirms the
 * enrolment in two-step verification with the code of the key disclosed.
 */
export async function enrollWithLink(
  link: URL,
  emailAddress: string,
): Promise<Enrolled> {
  await withLink(link, "/v1/sign-in-link/password", { password: PASSWORD });
  const enrollment = (await (
    await withLink(link, "/v1/sign-in-link/enrollment", {})
  ).json()) as { secret: string };
  const { code, step } = enrollmentCode(enrollment.secret);
  await withLink(link, "/v1/sign-in-link/enrollment/confirmation", { code });
  return { emailAddress, key: enrollment.secret, step };
}

/**
 * Creates the administrator `emailAddress` and enrols them through their
 * invitation link.
 */
export function enrolledAdministrator(
  emailAddress: string,
  displayName: string,
): Promise<Enrolled> {
  return enrollWithLink(
    new URL(createAdministrator(emailAddress, displayName)),
    emailAddress,
  );
}
