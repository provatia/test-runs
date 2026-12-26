/**
 * The global setup: imports the templates package into the credential's
 * tenant once, before the tests that deliver from it run in
 * parallel, since an import adds a version to each document the tenant
 * holds. Each of the package's tests is looked for, so that a tenant kept
 * from a run before one of them was added imports the package here, and
 * not while a test retrieves the package's content.
 */
import { importedTest } from "@provatia/kernel-testing/management";
import {
  TEMPLATES,
  TEMPLATES_ADAPTIVE,
} from "@provatia/kernel-testing/test-packages";

export default async function setup(): Promise<void> {
  await importedTest(TEMPLATES);
  await importedTest(TEMPLATES_ADAPTIVE);
}
