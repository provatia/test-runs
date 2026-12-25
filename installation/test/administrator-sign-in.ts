/**
 * The first sign-in of an administrator, made through the invitation link
 * the operator's command printed as the staff interface makes it: the
 * invitation page is loaded, the administrator is enrolled through the
 * link, signs in, and reads their staff member, whose display name is
 * printed.
 *
 * Usage: `node installation/test/administrator-sign-in.ts <invitation link> <email address>`
 */
import { fetchWithTimeout } from "../../tools/platform-testing/src/requests.ts";
import { enrollWithLink } from "../../tools/platform-testing/src/staff-members.ts";
import { staffSessionCookie } from "../../tools/platform-testing/src/staff-session.ts";

/** The answer to `request`, which must succeed. */
async function succeeding(request: Promise<Response>): Promise<Response> {
  const response = await request;
  if (!response.ok) {
    throw new Error(
      `${response.url} answered ${String(response.status)}: ${await response.text()}`,
    );
  }
  return response;
}

const [linkArgument = "", emailAddress = ""] = process.argv.slice(2);
const link = new URL(linkArgument);
const page = await (
  await succeeding(fetchWithTimeout(new URL(link.pathname, link)))
).text();
if (!page.includes('<div id="root">')) {
  throw new Error(`the invitation link shows no staff interface: ${page}`);
}

const enrolled = await enrollWithLink(link, emailAddress);
const cookie = await staffSessionCookie(link.origin, enrolled);
const me = (await (
  await succeeding(
    fetchWithTimeout(new URL("/v1/me", link), { headers: { cookie } }),
  )
).json()) as { readonly display_name: string };
process.stdout.write(`${me.display_name}\n`);
