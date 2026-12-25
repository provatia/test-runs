/**
 * The attempts a test of the player starts, stops, and reads through the
 * management API: commands that run in Node.js, which holds the API
 * credential, for a test in the browser, which has only candidate session
 * tokens.
 */
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";

import { SAMPLE_RATE, wave } from "@provatia/media-testing/wave";
import { releaseStage } from "@provatia/kernel-testing/cat-engine";
import {
  ADAPTIVE,
  attemptResult,
  deliverPackage,
  importedTest,
  manage,
  OPERATIONS,
  PLANETS,
  resumeAttempt,
  SAMPLE,
  startAttempt,
  type StartedAttempt,
  suspendAttempt,
  TIMING,
} from "@provatia/kernel-testing/management";

/** The delivery of the timing package, made by the first attempt started. */
let timingDelivery: Promise<string> | undefined;

/**
 * Starts an attempt of the timing package, whose time limits run from its
 * start, for a candidate of its own.
 */
async function startTimedAttempt(): Promise<StartedAttempt> {
  timingDelivery ??= deliverPackage(TIMING);
  return startAttempt(
    await timingDelivery,
    `candidate-timing-${crypto.randomUUID()}`,
  );
}

/**
 * Starts an attempt of the sample test, or of the one that takes comments
 * where `takesComments` asks for it, in a delivery of its own that ends
 * `seconds` from now, for a candidate of its own.
 */
async function startEndingAttempt(
  seconds: number,
  takesComments = false,
): Promise<StartedAttempt> {
  const endsAt = new Date(Date.now() + seconds * 1000).toISOString();
  return startAttempt(
    await deliverPackage(takesComments ? OPERATIONS : SAMPLE, "none", endsAt),
    `candidate-ending-${crypto.randomUUID()}`,
  );
}

/** The delivery of the adaptive package, made by the first attempt started. */
let adaptiveDelivery: Promise<string> | undefined;

/**
 * Starts an attempt of the adaptive package, whose CAT engine holds each
 * stage until `releaseStage` lets it go, for a candidate of its own, with
 * the candidate's PNP document `pnpDocument` where one is given.
 */
async function startAdaptiveAttempt(
  pnpDocument?: string,
): Promise<StartedAttempt> {
  adaptiveDelivery ??= deliverPackage(ADAPTIVE);
  return startAttempt(
    await adaptiveDelivery,
    `candidate-adaptive-${crypto.randomUUID()}`,
    pnpDocument,
  );
}

/**
 * The test of the planets items in two test parts navigated in nonlinear
 * mode: `math`, titled "Matematika Dasar", of `I1`, and `english`, titled
 * "Bahasa Inggris", of `I2` and `I3`.
 */
const SUBTESTS = `<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets-subtests" title="Planets in two parts">
  <qti-test-part identifier="math" title="Matematika Dasar" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/item-1.xml"/>
    </qti-assessment-section>
  </qti-test-part>
  <qti-test-part identifier="english" title="Bahasa Inggris" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S2" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I2" href="items/item-2.xml"/>
      <qti-assessment-item-ref identifier="I3" href="items/item-3.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>`;

/**
 * The test of {@link SUBTESTS}, imported, with the planets items, from a
 * copy of the planets package whose test it replaces, by the first attempt
 * started.
 */
let subtests: Promise<string> | undefined;

/** A scheduled attempt started, and when its part `english` opens. */
interface ScheduledAttempt extends StartedAttempt {
  readonly englishOpensAt: string;
}

/**
 * Starts an attempt of {@link SUBTESTS} for a candidate of its own, in a
 * delivery of its own whose `math` opens `mathOpens` seconds from now and
 * closes as `english` opens, `turn` seconds from now, which closes an hour
 * from now.
 */
async function startScheduledAttempt(
  mathOpens: number,
  turn: number,
): Promise<ScheduledAttempt> {
  subtests ??= (() => {
    const directory = mkdtempSync(join(tmpdir(), "provatia-subtests-"));
    cpSync(PLANETS.directory, directory, { recursive: true });
    writeFileSync(join(directory, "test.xml"), SUBTESTS);
    return importedTest({
      directory: pathToFileURL(`${directory}/`),
      test: "planets-subtests",
    });
  })();
  const test = await subtests;
  const { version } = (await manage("GET", `/v1/tests/${test}`)) as {
    version: number;
  };
  const at = (seconds: number) =>
    new Date(Date.now() + seconds * 1000).toISOString();
  const englishOpensAt = at(turn);
  const delivery = await manage("POST", "/v1/deliveries", {
    test,
    test_version: version,
    part_schedule: [
      { test_part: "math", opens_at: at(mathOpens), closes_at: englishOpensAt },
      { test_part: "english", opens_at: englishOpensAt, closes_at: at(3600) },
    ],
  });
  const started = await startAttempt(
    delivery["id"] as string,
    `candidate-scheduled-${crypto.randomUUID()}`,
  );
  return { ...started, englishOpensAt };
}

/** The time limits of one item reference, in seconds. */
interface ItemLimits {
  readonly item: "I1" | "I3";
  readonly minimum?: number;
  readonly maximum?: number;
}

/**
 * A test of the planets items `I1`, `I2`, and `I3` in one test part
 * navigated in linear mode and submitted together, the item `timed` names
 * with its time limits.
 */
function linearTest(identifier: string, timed: ItemLimits | undefined): string {
  const reference = (item: string, file: string) => {
    if (timed?.item !== item) {
      return `<qti-assessment-item-ref identifier="${item}" href="items/${file}"/>`;
    }
    const minimum =
      timed.minimum === undefined ? "" : ` min-time="${String(timed.minimum)}"`;
    const maximum =
      timed.maximum === undefined ? "" : ` max-time="${String(timed.maximum)}"`;
    return `<qti-assessment-item-ref identifier="${item}" href="items/${file}"><qti-time-limits${minimum}${maximum}/></qti-assessment-item-ref>`;
  };
  return `<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="${identifier}" title="Planets in a line">
  <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="simultaneous">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      ${reference("I1", "item-1.xml")}
      ${reference("I2", "item-2.xml")}
      ${reference("I3", "item-3.xml")}
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>`;
}

/** The tests of {@link linearTest} imported, by their QTI identifiers. */
const linearTests = new Map<string, Promise<string>>();

/**
 * Starts an attempt of {@link linearTest} for a candidate of its own, in a
 * delivery of its own.
 */
async function startLinearAttempt(
  timed: ItemLimits | undefined,
): Promise<StartedAttempt> {
  const identifier = `planets-linear-${timed === undefined ? "untimed" : [timed.item, timed.minimum ?? 0, timed.maximum ?? 0].join("-")}`;
  let imported = linearTests.get(identifier);
  if (imported === undefined) {
    const directory = mkdtempSync(join(tmpdir(), "provatia-linear-"));
    cpSync(PLANETS.directory, directory, { recursive: true });
    writeFileSync(join(directory, "test.xml"), linearTest(identifier, timed));
    imported = importedTest({
      directory: pathToFileURL(`${directory}/`),
      test: identifier,
    });
    linearTests.set(identifier, imported);
  }
  const test = await imported;
  const { version } = (await manage("GET", `/v1/tests/${test}`)) as {
    version: number;
  };
  const delivery = await manage("POST", "/v1/deliveries", {
    test,
    test_version: version,
  });
  return startAttempt(
    delivery["id"] as string,
    `candidate-linear-${crypto.randomUUID()}`,
  );
}

/** An item that plays a tone twice beside a question about it. */
const LISTENING = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="listening" title="Listening" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
  <qti-item-body>
    <qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="2">
      <audio src="../sounds/tone.wav"/>
    </qti-media-interaction>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>How many tones did you hear?</qti-prompt>
      <qti-simple-choice identifier="ChoiceA">One</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Two</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
</qti-assessment-item>`;

/** An item of two recordings, each played twice at most, that asks nothing else. */
const TONE = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="tone-alone" title="Tone" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
  <qti-response-declaration identifier="PLAYS_AGAIN" cardinality="single" base-type="integer"/>
  <qti-item-body>
    <qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="2">
      <qti-prompt>Listen to the tone.</qti-prompt>
      <audio src="../sounds/tone.wav"/>
    </qti-media-interaction>
    <qti-media-interaction response-identifier="PLAYS_AGAIN" autostart="false" max-plays="2">
      <qti-prompt>Or to the same tone here.</qti-prompt>
      <audio src="../sounds/tone.wav"/>
    </qti-media-interaction>
  </qti-item-body>
</qti-assessment-item>`;

/**
 * The test `identifier` names, `test`, imported from a copy of the planets
 * package whose test it replaces, with `items`, by their identifiers, and
 * `files`, by their paths, which each of the items may use.
 */
function importedWithFiles(
  identifier: string,
  test: string,
  items: Readonly<Record<string, string>>,
  files: Readonly<Record<string, string | Uint8Array>>,
): Promise<string> {
  const directory = mkdtempSync(join(tmpdir(), "provatia-files-"));
  cpSync(PLANETS.directory, directory, { recursive: true });
  const paths = Object.keys(files);
  for (const [path, content] of Object.entries(files)) {
    mkdirSync(join(directory, dirname(path)), { recursive: true });
    writeFileSync(join(directory, path), content);
  }
  writeFileSync(join(directory, "test.xml"), test);
  const names = Object.keys(items);
  for (const [name, item] of Object.entries(items)) {
    writeFileSync(join(directory, "items", `${name}.xml`), item);
  }
  const uses = paths
    .map((_, index) => `<dependency identifierref="file-${index}"/>`)
    .join("");
  const manifest = join(directory, "imsmanifest.xml");
  writeFileSync(
    manifest,
    readFileSync(manifest, "utf8")
      .replace(
        '<dependency identifierref="item-3"/>',
        `<dependency identifierref="item-3"/>${names
          .map((name) => `<dependency identifierref="${name}"/>`)
          .join("")}`,
      )
      .replace(
        "</resources>",
        `${names
          .map(
            (name) =>
              `<resource identifier="${name}" type="imsqti_item_xmlv3p0" href="items/${name}.xml"><file href="items/${name}.xml"/>${uses}</resource>`,
          )
          .join("")}
${paths
  .map(
    (path, index) =>
      `<resource identifier="file-${index}" type="webcontent" href="${path}"><file href="${path}"/></resource>`,
  )
  .join("")}
  </resources>`,
      ),
  );
  return importedTest({
    directory: pathToFileURL(`${directory}/`),
    test: identifier,
  });
}

/**
 * The test of {@link LISTENING}, {@link TONE}, and the planets item `I3`,
 * in one test part navigated in linear mode, imported with them by the
 * first attempt started.
 */
let listening: Promise<string> | undefined;

/** Starts an attempt of the test of {@link listening}, for a candidate of its own. */
async function startListeningAttempt(): Promise<StartedAttempt> {
  listening ??= importedWithFiles(
    "planets-listening",
    `<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets-listening" title="Listening in a line">
  <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="simultaneous">
    <qti-assessment-section identifier="S1" title="Listening" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/listening.xml"/>
      <qti-assessment-item-ref identifier="I2" href="items/tone-alone.xml"/>
      <qti-assessment-item-ref identifier="I3" href="items/item-3.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>`,
    { listening: LISTENING, "tone-alone": TONE },
    {
      "sounds/tone.wav": readFileSync(
        new URL(
          "../../../../content/operations/sounds/tone.wav",
          import.meta.url,
        ),
      ),
    },
  );
  const test = await listening;
  const { version } = (await manage("GET", `/v1/tests/${test}`)) as {
    version: number;
  };
  const delivery = await manage("POST", "/v1/deliveries", {
    test,
    test_version: version,
  });
  return startAttempt(
    delivery["id"] as string,
    `candidate-listening-${crypto.randomUUID()}`,
  );
}

/** An item "Olympus Mons" that asks for a text. */
const OLYMPUS = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="olympus" title="Olympus Mons" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-item-body>
    <qti-extended-text-interaction response-identifier="RESPONSE">
      <qti-prompt>How high is this volcano of Mars?</qti-prompt>
    </qti-extended-text-interaction>
  </qti-item-body>
</qti-assessment-item>`;

/** An item of a recording that is played once. */
const PLAYED_ONCE = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="played-once" title="Once" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
  <qti-item-body>
    <qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="1">
      <qti-prompt>Listen once.</qti-prompt>
      <audio src="../sounds/tone.wav"/>
    </qti-media-interaction>
  </qti-item-body>
</qti-assessment-item>`;

/** An item that records an answer of 45 seconds without a preparation. */
const SPOKEN = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="spoken" title="Your town" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="file"/>
  <qti-item-body>
    <qti-portable-custom-interaction response-identifier="RESPONSE" module="recording" custom-interaction-type-identifier="urn:provatia:interaction:recording" data-preparation-seconds="0" data-response-seconds="45">
      <qti-prompt>Describe your town.</qti-prompt>
      <qti-interaction-modules><qti-interaction-module id="recording" primary-path="modules/recording"/></qti-interaction-modules>
      <qti-interaction-markup/>
    </qti-portable-custom-interaction>
  </qti-item-body>
</qti-assessment-item>`;

/** The seconds of the recording of {@link PLAYED_ONCE}. */
const PLAYED_SECONDS = 60;

/**
 * The test of {@link OLYMPUS}, {@link PLAYED_ONCE}, and {@link SPOKEN}, of 20
 * minutes, imported by the first attempt started.
 */
let interrupted: Promise<string> | undefined;

/**
 * Starts an attempt of the test of {@link interrupted} for a candidate of its
 * own who is granted breaks, in a delivery of its own that limits them to
 * `breakSeconds` where they are given.
 */
export async function startAttemptWithBreaks(
  breakSeconds: number | undefined,
): Promise<StartedAttempt> {
  interrupted ??= importedWithFiles(
    "planets-breaks",
    `<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets-breaks" title="Planets with breaks">
  <qti-time-limits max-time="1200"/>
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="simultaneous">
    <qti-item-session-control allow-comment="true"/>
    <qti-assessment-section identifier="S1" title="Mars" visible="true">
      <qti-assessment-item-ref identifier="OLYMPUS" href="items/olympus.xml"/>
      <qti-assessment-item-ref identifier="ONCE" href="items/played-once.xml"/>
      <qti-assessment-item-ref identifier="SPOKEN" href="items/spoken.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>`,
    { olympus: OLYMPUS, "played-once": PLAYED_ONCE, spoken: SPOKEN },
    {
      "sounds/tone.wav": wave(
        new Uint8Array(PLAYED_SECONDS * SAMPLE_RATE).fill(128),
      ),
      // The player records itself, and never runs the module.
      "modules/recording.js": "",
    },
  );
  const test = await interrupted;
  const { version } = (await manage("GET", `/v1/tests/${test}`)) as {
    version: number;
  };
  const delivery = await manage("POST", "/v1/deliveries", {
    test,
    test_version: version,
    ...(breakSeconds === undefined ? {} : { break_seconds: breakSeconds }),
  });
  return startAttempt(
    delivery["id"] as string,
    `candidate-breaks-${crypto.randomUUID()}`,
    '<access-for-all-pnp xmlns="http://www.imsglobal.org/xsd/qti/qtiv3p0/imsafa3p0pnp_v1p0"><environment><breaks>true</breaks></environment></access-for-all-pnp>',
  );
}

/** The commands, as Vitest gives them to the tests in the browser. */
export const ATTEMPT_COMMANDS = {
  attemptResult: (_context: unknown, attempt: string) => attemptResult(attempt),
  startTimedAttempt: () => startTimedAttempt(),
  startEndingAttempt: (
    _context: unknown,
    seconds: number,
    takesComments?: boolean,
  ) => startEndingAttempt(seconds, takesComments),
  startAdaptiveAttempt: (_context: unknown, pnpDocument?: string) =>
    startAdaptiveAttempt(pnpDocument),
  startScheduledAttempt: (_context: unknown, mathOpens: number, turn: number) =>
    startScheduledAttempt(mathOpens, turn),
  startListeningAttempt: () => startListeningAttempt(),
  startAttemptWithBreaks: (
    _context: unknown,
    breakSeconds: number | undefined,
  ) => startAttemptWithBreaks(breakSeconds),
  startLinearAttempt: (_context: unknown, timed: ItemLimits | undefined) =>
    startLinearAttempt(timed),
  releaseStage: (
    _context: unknown,
    operation: "createSession" | "submitResults",
  ) => releaseStage(operation),
  suspendAttempt: (_context: unknown, attempt: string) =>
    suspendAttempt(attempt),
  resumeAttempt: (_context: unknown, attempt: string) => resumeAttempt(attempt),
  terminateAttempt: async (_context: unknown, attempt: string) => {
    await manage("POST", `/v1/attempts/${attempt}/termination`);
  },
};

declare module "vitest/browser" {
  interface BrowserCommands {
    /**
     * The result of a completed attempt, read with the API credential by
     * the command above.
     */
    attemptResult: (attempt: string) => Promise<Record<string, unknown>>;
    /**
     * An attempt of the timing package started by the command above, as
     * the test opens it.
     */
    startTimedAttempt: () => Promise<StartedAttempt>;
    /**
     * An attempt of the sample test, or of the one that takes comments, in a
     * delivery that ends `seconds` from now, started by the command above, as
     * the test opens it.
     */
    startEndingAttempt: (
      seconds: number,
      takesComments?: boolean,
    ) => Promise<StartedAttempt>;
    /**
     * An attempt of the adaptive package started by the command above, as
     * the test opens it.
     */
    startAdaptiveAttempt: (pnpDocument?: string) => Promise<StartedAttempt>;
    /**
     * An attempt of the test in two scheduled parts, started by the command
     * above, as the test opens it, with when its part `english` opens.
     */
    startScheduledAttempt: (
      mathOpens: number,
      turn: number,
    ) => Promise<ScheduledAttempt>;
    /**
     * An attempt of a linear test of a question about a recording, a
     * recording alone, and a question, started by the command above.
     */
    startListeningAttempt: () => Promise<StartedAttempt>;
    /**
     * An attempt, whose candidate is granted breaks of `breakSeconds` together
     * or of any time, of a test of a text, a recording of a minute played
     * once, and a spoken answer, started by the command above.
     */
    startAttemptWithBreaks: (breakSeconds?: number) => Promise<StartedAttempt>;
    /**
     * An attempt of a linear test of three items, `timed` naming one with
     * its time limits, started by the command above.
     */
    startLinearAttempt: (
      timed: ItemLimits | undefined,
    ) => Promise<StartedAttempt>;
    /**
     * Lets the test CAT engine send the stage it holds in answer to
     * `operation`, by the command above.
     */
    releaseStage: (
      operation: "createSession" | "submitResults",
    ) => Promise<void>;
    /** Suspends an attempt, as a client does, by the command above. */
    suspendAttempt: (attempt: string) => Promise<void>;
    /** Resumes a suspended attempt, as a client does, by the command above. */
    resumeAttempt: (attempt: string) => Promise<void>;
    /** Ends an attempt, as a client does, by the command above. */
    terminateAttempt: (attempt: string) => Promise<void>;
  }
}
