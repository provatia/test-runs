/** Candidate files as the responses that refer to them carry them. */

/**
 * The identifier of the candidate file that `response`, a file response in
 * the JSON binding of QTI values, refers to; throws when it refers to none.
 */
export function candidateFileOf(response: unknown): string {
  const base =
    typeof response === "object" && response !== null && "base" in response
      ? response.base
      : undefined;
  const file =
    typeof base === "object" && base !== null && "file" in base
      ? base.file
      : undefined;
  if (
    typeof file !== "object" ||
    file === null ||
    !("id" in file) ||
    typeof file.id !== "string"
  ) {
    throw new Error("the response refers to no candidate file");
  }
  return file.id;
}
