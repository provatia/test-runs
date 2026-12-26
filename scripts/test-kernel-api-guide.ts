/**
 * Runs every shell block of the kernel's API guide, docs/kernel-api/*.md, in
 * one shell against a running kernel, and fails when a block prints other
 * than the output its page shows after it. docs/kernel-api/README.md states
 * what the commands need.
 */
import { runGuide } from "./lib/guide.ts";

/** Timeout of the request that reads whether the tenant holds content. */
const REQUEST_TIMEOUT_MILLISECONDS = 30_000;

const { PROVATIA_URL: url, PROVATIA_CREDENTIAL: credential } = process.env;
if (url === undefined || credential === undefined) {
  throw new Error(
    "set PROVATIA_URL to the base URL of a running kernel, and PROVATIA_CREDENTIAL to an API credential, as docs/kernel-api/README.md describes",
  );
}
// The pages create content with fixed QTI identifiers, which a tenant that
// already holds content may have taken.
const content = await fetch(new URL("/v1/content?limit=1", url), {
  headers: { Authorization: `Bearer ${credential}` },
  signal: AbortSignal.timeout(REQUEST_TIMEOUT_MILLISECONDS),
});
const { data } = (await content.json()) as { data: unknown[] };
if (!content.ok || data.length > 0) {
  throw new Error(
    "the API guide runs in a tenant that holds no content; PROVATIA_CREDENTIAL's tenant holds some",
  );
}
await runGuide("docs/kernel-api", {});
