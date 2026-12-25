/** The environment variables that name the kernel and the test CAT engine under test. */

/**
 * The value of the environment variable `name`, which must be set; the
 * error for an unset one asks for it to be set to `purpose`.
 */
export function requiredEnvironmentVariable(
  name: string,
  purpose: string,
): string {
  const value = process.env[name];
  if (value === undefined || value === "") {
    throw new Error(`set ${name} to ${purpose}`);
  }
  return value;
}

/** The base URL of the kernel under test. */
export function kernelUrl(): string {
  return requiredEnvironmentVariable(
    "PROVATIA_URL",
    "the base URL of a running kernel",
  );
}

/** The API credential the management requests are made with. */
export function apiCredential(): string {
  return requiredEnvironmentVariable(
    "PROVATIA_CREDENTIAL",
    "an API credential with the scopes scripts/test-with-kernel.sh gives it",
  );
}

/** The operator credential, which creates tenants and issues their API credentials. */
export function operatorCredential(): string {
  return requiredEnvironmentVariable(
    "PROVATIA_OPERATOR_CREDENTIAL",
    "the operator credential of the kernel under test",
  );
}

/**
 * The base URL of the test CAT engine, `tools/provatia-test-cat-engine`,
 * that `scripts/test-with-kernel.sh` starts for its run.
 */
export function testCatEngineUrl(): string {
  return requiredEnvironmentVariable(
    "PROVATIA_TEST_CAT_ENGINE_URL",
    "the base URL of a running test CAT engine",
  );
}
