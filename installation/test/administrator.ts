/**
 * The first administrator of an installation: signs in through the invitation
 * link that the operator's command printed, as the staff interface has them
 * do, and publishes an examination. Run as
 * `node installation/test/administrator.ts <invitation link> <email address> <candidates>`,
 * with the platform's address in `PROVATIA_PLATFORM_PUBLIC_URL`. It prints
 * the display name of the staff member who signed in, and then the access
 * code of each candidate, a line each.
 */
import { publishExamination } from "../../tools/platform-testing/src/examinations.ts";
import { fetchWithTimeout } from "../../tools/platform-testing/src/requests.ts";
import { enrollWithLink } from "../../tools/platform-testing/src/staff-members.ts";
import {
  asStaff,
  signInForTests,
} from "../../tools/platform-testing/src/staff-session.ts";

const [linkArgument = "", emailAddress = "", candidates = ""] =
  process.argv.slice(2);
const link = new URL(linkArgument);
const page = await (
  await fetchWithTimeout(new URL(link.pathname, link))
).text();
if (!page.includes('<div id="root">')) {
  throw new Error(`the invitation link shows no staff interface: ${page}`);
}

await signInForTests(await enrollWithLink(link, emailAddress));
const me = await asStaff<{ readonly display_name: string }>("GET", "/v1/me");
console.log(me.display_name);
const { entries } = await publishExamination(Number(candidates), {
  admitted_by: "automatic",
});
for (const { accessCode } of entries) {
  console.log(accessCode);
}
