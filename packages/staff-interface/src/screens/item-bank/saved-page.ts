/** The page that shows an author what they saved. */

/**
 * The path of the page of the content `id`, just saved as `version`. Where
 * that is a change of the version `changed` and another was saved between the
 * two, the path names `changed`, by which the page tells of the other.
 */
export function savedPage(
  id: string,
  version: number,
  changed: number | undefined,
): string {
  const isNext = changed === undefined || version === changed + 1;
  return `/item-bank/${id}${isNext ? "" : `?changed=${String(changed)}`}`;
}
