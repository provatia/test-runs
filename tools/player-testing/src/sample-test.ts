/**
 * The items of the sample test, `content/sample/`, which `content/README.md`
 * describes: each made after a rendering fixture, at the fixture's path below
 * `items/`, whose answers it takes.
 */

/** An item reference of the sample test. */
interface SampleItemReference {
  /** The identifier of the item reference. */
  readonly key: string;
  /** The path of its rendering fixture under `conformance/fixtures/rendering/`. */
  readonly fixture: string;
}

/**
 * The item references of `test`, the sample test's `test.xml` as text, in
 * its order, each with the rendering fixture its item is made after.
 */
export function sampleItemReferences(test: string): SampleItemReference[] {
  return [
    ...test.matchAll(
      /<qti-assessment-item-ref identifier="([^"]+)" href="items\/([^"]+)\/item\.xml"\/>/g,
    ),
  ].map(([, key = "", fixture = ""]) => ({ key, fixture }));
}
