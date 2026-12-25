/** What the kernel's result holds of the responses a test gives. */

/**
 * `responses` as the kernel's result holds them: a file by its name and
 * media type, without the bytes, which the kernel keeps in a candidate
 * file.
 */
export function asRecorded(
  responses: Readonly<Record<string, unknown>>,
): unknown {
  return JSON.parse(
    JSON.stringify(responses, (key, value: unknown) =>
      key === "data" ? undefined : value,
    ),
  );
}
