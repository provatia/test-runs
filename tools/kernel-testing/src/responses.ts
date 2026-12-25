/** Answers of a stand-in for the kernel. */

/** A response whose body is `body` as JSON, of the media type `type`. */
export function jsonResponse(
  body: unknown,
  status = 200,
  type = "application/json",
): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": type },
  });
}
