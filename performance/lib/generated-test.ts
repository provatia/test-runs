/**
 * The content package of a generated test: choice items scored by the
 * standard template `match_correct`, in one nonlinear part submitted item by
 * item, whose outcome processing sums their scores.
 */
import { randomBytes } from "node:crypto";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { packageArchive } from "@provatia/kernel-testing/package-archive";

/** The namespace and schema attributes of a QTI 3 document's root. */
export const QTI = `xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
    xsi:schemaLocation="http://www.imsglobal.org/xsd/imsqtiasi_v3p0 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqti_asiv3p0p1_v1p0.xsd"`;

/** A test to generate. */
export interface GeneratedTest {
  readonly items: number;
  /** The maximum time of the test, if it has one. */
  readonly maxTimeSeconds?: number;
  /** A test outcome that a cohort score of `SCORE` can be written to. */
  readonly cohortOutcome?: string;
  /** Media files that no item refers to, of random bytes, which no archive shortens. */
  readonly media?: { readonly files: number; readonly bytes: number };
  /** The right choice of the first item, `ChoiceA` when omitted. */
  readonly firstKey?: string;
}

/** The files of a package, by path. */
type Files = Iterable<readonly [path: string, content: string | Uint8Array]>;

/** `line` for each number from 1 to `count`. */
export function lines(count: number, line: (number: number) => string): string {
  return Array.from({ length: count }, (_, index) => line(index + 1)).join(
    "\n",
  );
}

function itemDocument(number: number, key = "ChoiceA"): string {
  return `<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item ${QTI}
    identifier="generated-item-${String(number)}" title="Item ${String(number)}" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response>
      <qti-value>${key}</qti-value>
    </qti-correct-response>
  </qti-response-declaration>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>Question ${String(number)}</qti-prompt>
      <qti-simple-choice identifier="ChoiceA">Answer A</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Answer B</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceC">Answer C</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>
`;
}

function testDocument({
  items,
  maxTimeSeconds,
  cohortOutcome,
}: GeneratedTest): string {
  const cohortDeclaration =
    cohortOutcome === undefined
      ? ""
      : `<qti-outcome-declaration identifier="${cohortOutcome}" cardinality="single" base-type="float" external-scored="externalMachine"/>`;
  const timeLimits =
    maxTimeSeconds === undefined
      ? ""
      : `<qti-time-limits max-time="${String(maxTimeSeconds)}"/>`;
  return `<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-test ${QTI}
    identifier="generated-test" title="Generated test">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  ${cohortDeclaration}
  ${timeLimits}
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Items" visible="true">
${lines(items, (number) => `      <qti-assessment-item-ref identifier="I${String(number)}" href="items/${String(number)}.xml"/>`)}
    </qti-assessment-section>
  </qti-test-part>
  <qti-outcome-processing>
    <qti-set-outcome-value identifier="SCORE">
      <qti-sum>
        <qti-test-variables variable-identifier="SCORE"/>
      </qti-sum>
    </qti-set-outcome-value>
  </qti-outcome-processing>
</qti-assessment-test>
`;
}

/** The manifest of a package whose resources are `resources`, as XML. */
export function manifestDocument(resources: string): string {
  return `<?xml version="1.0" encoding="UTF-8"?>
<manifest xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1"
    xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"
    xsi:schemaLocation="http://www.imsglobal.org/xsd/qti/qtiv3p0/imscp_v1p1 https://purl.imsglobal.org/spec/qti/v3p0/schema/xsd/imsqtiv3p0_imscpv1p2_v1p0.xsd"
    identifier="generated-package">
  <metadata>
    <schema>QTI Package</schema>
    <schemaversion>3.0.0</schemaversion>
  </metadata>
  <organizations/>
  <resources>
${resources}
  </resources>
</manifest>
`;
}

/** The resources of the items 1 to `items` of a package, as XML. */
export function itemResources(items: number): string {
  return lines(
    items,
    (number) =>
      `    <resource identifier="item-${String(number)}" type="imsqti_item_xmlv3p0" href="items/${String(number)}.xml"><file href="items/${String(number)}.xml"/></resource>`,
  );
}

/** The files of the content package of `test`, by path. */
function* filesOf(test: GeneratedTest): Files {
  const { files, bytes } = test.media ?? { files: 0, bytes: 0 };
  yield [
    "imsmanifest.xml",
    manifestDocument(`    <resource identifier="test" type="imsqti_test_xmlv3p0" href="test.xml">
      <file href="test.xml"/>
${lines(test.items, (number) => `      <dependency identifierref="item-${String(number)}"/>`)}
    </resource>
${itemResources(test.items)}
${lines(files, (number) => `    <resource identifier="clip-${String(number)}" type="webcontent" href="media/${String(number)}.mp4"><file href="media/${String(number)}.mp4"/></resource>`)}`),
  ];
  yield ["test.xml", testDocument(test)];
  for (let number = 1; number <= test.items; number += 1) {
    const key = number === 1 ? test.firstKey : undefined;
    yield [`items/${String(number)}.xml`, itemDocument(number, key)];
  }
  for (let number = 1; number <= files; number += 1) {
    yield [`media/${String(number)}.mp4`, randomBytes(bytes)];
  }
}

/** The content package of `files`, as an archive. */
export function packageOf(files: Files): ReturnType<typeof packageArchive> {
  const directory = mkdtempSync(join(tmpdir(), "provatia-package-"));
  try {
    for (const [path, content] of files) {
      mkdirSync(dirname(join(directory, path)), { recursive: true });
      writeFileSync(join(directory, path), content);
    }
    return packageArchive(directory);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

/** The content package of `test`, as an archive. */
export function generatedPackage(
  test: GeneratedTest,
): ReturnType<typeof packageArchive> {
  return packageOf(filesOf(test));
}
