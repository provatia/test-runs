/**
 * A content package of items near the 100,000 elements and attributes that a
 * document may hold (`specs/qti/content-model` "Size of a document"), and
 * within the 2 MiB that one of a package may take
 * (`specs/kernel/content-repository` "Length of a document in a package"),
 * each of which names the elements it holds. A reader that searches them all
 * for each name takes the longest for these.
 */
import {
  itemResources,
  lines,
  manifestDocument,
  packageOf,
  QTI,
} from "./generated-test.ts";

/**
 * The item `identifier` of `body` whose response declaration, if any, is
 * `declaration`.
 */
function item(identifier: string, declaration: string, body: string): string {
  return `<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item ${QTI}
    identifier="${identifier}" title="Largest ${identifier}" adaptive="false" time-dependent="false">
${declaration}
  <qti-item-body>
${body}
  </qti-item-body>
</qti-assessment-item>
`;
}

/** A table of `cells` header cells, and one cell that names each of them four times. */
function tableItem(cells: number): string {
  const names = lines(cells, (number) => `h${String(number)}`);
  return item(
    "table",
    "",
    `<table><tbody><tr>
${lines(cells, (number) => `<th id="h${String(number)}"/>`)}
</tr><tr><td headers="${`${names} `.repeat(4)}"/></tr></tbody></table>`,
  );
}

/**
 * The declaration of a response of `type` whose key and mapping hold `values`
 * values, each written by `valueOf`.
 */
function declaration(
  type: string,
  values: number,
  valueOf: (number: number) => string,
): string {
  return `<qti-response-declaration identifier="RESPONSE" cardinality="multiple" base-type="${type}">
<qti-correct-response>
${lines(values, (number) => `<qti-value>${valueOf(number)}</qti-value>`)}
</qti-correct-response>
<qti-mapping>
${lines(values, (number) => `<qti-map-entry map-key="${valueOf(number)}" mapped-value="1"/>`)}
</qti-mapping>
</qti-response-declaration>`;
}

/** A choice interaction of `choices` choices, each of them in the key and the mapping. */
function choiceItem(choices: number): string {
  return item(
    "choice",
    declaration("identifier", choices, (number) => `C${String(number)}`),
    `<qti-choice-interaction response-identifier="RESPONSE" max-choices="0">
${lines(choices, (number) => `<qti-simple-choice identifier="C${String(number)}"/>`)}
</qti-choice-interaction>`,
  );
}

/** A match interaction of `pairs` choices on each side, each with its pair in the key and the mapping. */
function matchItem(pairs: number): string {
  const set = (side: string) => `<qti-simple-match-set>
${lines(pairs, (number) => `<qti-simple-associable-choice identifier="${side}${String(number)}" match-max="1"/>`)}
</qti-simple-match-set>`;
  return item(
    "match",
    declaration(
      "directedPair",
      pairs,
      (number) => `A${String(number)} B${String(number)}`,
    ),
    `<qti-match-interaction response-identifier="RESPONSE" max-associations="0">
${set("A")}
${set("B")}
</qti-match-interaction>`,
  );
}

/**
 * A table of 45,000 header cells, a choice interaction of 15,000 choices, and
 * a match interaction of 9,000 pairs, each a hundredth of that when `short`.
 */
export function largestItems(short: boolean): string[] {
  const count = (full: number) => (short ? full / 100 : full);
  return [
    tableItem(count(45_000)),
    choiceItem(count(15_000)),
    matchItem(count(9000)),
  ];
}

/** The package of the `largestItems`, as an archive. */
export function largestDocuments(short: boolean): ReturnType<typeof packageOf> {
  const items = largestItems(short);
  return packageOf([
    ["imsmanifest.xml", manifestDocument(itemResources(items.length))],
    ...items.map(
      (content, index) => [`items/${String(index + 1)}.xml`, content] as const,
    ),
  ]);
}
