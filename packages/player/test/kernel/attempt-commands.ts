/**
 * The attempts of tests that no package of `content/` holds, which commands
 * start in Node.js for a test in the browser.
 */
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { pathToFileURL } from "node:url";

import { releaseStage } from "@provatia/kernel-testing/cat-engine";
import { asCommands } from "@provatia/kernel-testing/commands";
import {
  importedTest,
  startAttemptOf,
  type StartedAttempt,
} from "@provatia/kernel-testing/management";
import { activated, pnpDocument } from "@provatia/kernel-testing/pnp-document";
import {
  CONTENT,
  OPERATIONS,
  PLANETS,
  type TestPackage,
} from "@provatia/kernel-testing/test-packages";
import { SAMPLE_RATE, wave } from "@provatia/media-testing/wave";

/** The packages written so far, by the identifier of their test. */
const written = new Map<string, TestPackage>();

process.on("exit", () => {
  for (const { directory } of written.values()) {
    rmSync(new URL(directory), { recursive: true, force: true });
  }
});

/**
 * A copy of the planets package whose test is `test`, of the identifier
 * `identifier`, with `items`, by their identifiers, and `files`, by their
 * paths, which each of the items may use: a passage where the path ends in
 * `.xml`.
 */
function planetsWith(
  identifier: string,
  test: string,
  items: Readonly<Record<string, string>> = {},
  files: Readonly<Record<string, string | Uint8Array>> = {},
): TestPackage {
  const held = written.get(identifier);
  if (held !== undefined) {
    return held;
  }
  const directory = mkdtempSync(join(tmpdir(), "provatia-planets-"));
  cpSync(new URL(PLANETS.directory, CONTENT), directory, { recursive: true });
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
      `<resource identifier="file-${index}" type="${path.endsWith(".xml") ? "imsqti_stimulus_xmlv3p0" : "webcontent"}" href="${path}"><file href="${path}"/></resource>`,
  )
  .join("")}
  </resources>`,
      ),
  );
  const testPackage = {
    directory: pathToFileURL(`${directory}/`).href,
    test: identifier,
  };
  written.set(identifier, testPackage);
  return testPackage;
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
 * Starts an attempt of {@link SUBTESTS} whose `math` opens `mathOpens` seconds
 * from now and closes as `english` opens, `turn` seconds from now, which closes
 * an hour from now.
 */
async function startScheduledAttempt(
  mathOpens: number,
  turn: number,
): Promise<StartedAttempt & { readonly englishOpensAt: string }> {
  const subtests = planetsWith("planets-subtests", SUBTESTS);
  // An import takes seconds, and the times of the parts run from here.
  await importedTest(subtests);
  const at = (seconds: number) =>
    new Date(Date.now() + seconds * 1000).toISOString();
  const englishOpensAt = at(turn);
  const started = await startAttemptOf(subtests, {
    part_schedule: [
      { test_part: "math", opens_at: at(mathOpens), closes_at: englishOpensAt },
      { test_part: "english", opens_at: englishOpensAt, closes_at: at(3600) },
    ],
  });
  return { ...started, englishOpensAt };
}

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

/** The module {@link SPOKEN} names, which the player never runs. */
const RECORDING_MODULE = { "modules/recording.js": "" };

/**
 * Starts an attempt of three items in a linear part, the first of which, the
 * planets item `item-1` or {@link SPOKEN}, has the time limit `limit` of
 * `seconds`, and two of the planets follow.
 */
function startTimedQuestion(
  limit: "min-time" | "max-time",
  seconds: number,
  question: "item-1" | "spoken" = "item-1",
): Promise<StartedAttempt> {
  const identifier = `planets-${question}-${limit}-${seconds}`;
  return startAttemptOf(
    planetsWith(
      identifier,
      `<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="${identifier}" title="Planets in a line">
  <qti-test-part identifier="P1" navigation-mode="linear" submission-mode="simultaneous">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/${question}.xml"><qti-time-limits ${limit}="${seconds}"/></qti-assessment-item-ref>
      <qti-assessment-item-ref identifier="I2" href="items/item-2.xml"/>
      <qti-assessment-item-ref identifier="I3" href="items/item-3.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>`,
      { spoken: SPOKEN },
      RECORDING_MODULE,
    ),
  );
}

/** A question about a passage, of both of which the title tells the answer. */
const TOLD = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="told" title="Answer: Phobos" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-assessment-stimulus-ref identifier="moons" href="../moons.xml"/>
  <qti-item-body>
    <p>Its name is <qti-text-entry-interaction response-identifier="RESPONSE"/>.</p>
  </qti-item-body>
</qti-assessment-item>`;

/** The passage of {@link TOLD}. */
const MOONS = `<qti-assessment-stimulus xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="moons" title="Text on Phobos">
  <qti-stimulus-body><p>The larger moon of Mars rises in the west.</p></qti-stimulus-body>
</qti-assessment-stimulus>`;

/**
 * Starts an attempt of {@link TOLD}, which is open for 5 seconds, and of the
 * planets items `I2` and `I3` in a nonlinear part, whose review shows all.
 */
function startToldQuestion(): Promise<StartedAttempt> {
  return startAttemptOf(
    planetsWith(
      "planets-told",
      `<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets-told" title="Planets with a passage">
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="simultaneous">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/told.xml"><qti-time-limits max-time="5"/></qti-assessment-item-ref>
      <qti-assessment-item-ref identifier="I2" href="items/item-2.xml"/>
      <qti-assessment-item-ref identifier="I3" href="items/item-3.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>`,
      { told: TOLD },
      { "moons.xml": MOONS },
    ),
    { review_policy: "responses_and_solutions" },
  );
}

/** A question of two choices that its candidate hands in with a button. */
const HANDED_IN = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="handed-in" title="Morning star" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier"/>
  <qti-response-declaration identifier="DONE" cardinality="single" base-type="boolean"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1" class="qti-labels-upper-alpha">
      <qti-prompt>Which planet is called the evening star?</qti-prompt>
      <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Neptune</qti-simple-choice>
    </qti-choice-interaction>
    <p><qti-end-attempt-interaction response-identifier="DONE" title="Hand in"/></p>
  </qti-item-body>
</qti-assessment-item>`;

/**
 * Starts an attempt of {@link HANDED_IN}, which may be answered once and not
 * be reviewed, and of the planets items `I2` and `I3`, in a nonlinear part.
 */
function startUnreviewableQuestion(): Promise<StartedAttempt> {
  return startAttemptOf(
    planetsWith(
      "planets-handed-in",
      `<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets-handed-in" title="Planets handed in">
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/handed-in.xml"><qti-item-session-control allow-review="false"/></qti-assessment-item-ref>
      <qti-assessment-item-ref identifier="I2" href="items/item-2.xml"/>
      <qti-assessment-item-ref identifier="I3" href="items/item-3.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>`,
      { "handed-in": HANDED_IN },
    ),
  );
}

/**
 * A question that shows a hint once its button is pressed, and an explanation
 * once an answer is checked.
 */
const EXPLAINED = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="explained" title="Morning star" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response><qti-value>ChoiceA</qti-value></qti-correct-response>
  </qti-response-declaration>
  <qti-response-declaration identifier="HINT" cardinality="single" base-type="boolean"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float">
    <qti-default-value><qti-value>0</qti-value></qti-default-value>
  </qti-outcome-declaration>
  <qti-outcome-declaration identifier="SHOWN" cardinality="single" base-type="identifier"/>
  <qti-item-body>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-prompt>Which planet is called the evening star?</qti-prompt>
      <qti-simple-choice identifier="ChoiceA">Venus</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Neptune</qti-simple-choice>
    </qti-choice-interaction>
    <qti-feedback-block outcome-identifier="SHOWN" identifier="HINTED" show-hide="show">
      <qti-content-body><p>It is the brightest of them.</p></qti-content-body>
    </qti-feedback-block>
    <qti-feedback-block outcome-identifier="SHOWN" identifier="CHECKED" show-hide="show">
      <qti-content-body><p>Venus follows the Sun as it sets.</p></qti-content-body>
    </qti-feedback-block>
    <p><qti-end-attempt-interaction response-identifier="HINT" title="Show hint" count-attempt="false"/></p>
  </qti-item-body>
  <qti-response-processing>
    <qti-response-condition>
      <qti-response-if>
        <qti-variable identifier="HINT"/>
        <qti-set-outcome-value identifier="SHOWN"><qti-base-value base-type="identifier">HINTED</qti-base-value></qti-set-outcome-value>
      </qti-response-if>
      <qti-response-else>
        <qti-set-outcome-value identifier="SHOWN"><qti-base-value base-type="identifier">CHECKED</qti-base-value></qti-set-outcome-value>
      </qti-response-else>
    </qti-response-condition>
  </qti-response-processing>
</qti-assessment-item>`;

/**
 * Starts an attempt of {@link EXPLAINED}, which may be answered twice, within
 * `seconds` where they are given, and of the planets items `I2` and `I3`, in a
 * part navigated in `mode` that shows its explanations after each question.
 */
function startPracticeAttempt(
  mode: "linear" | "nonlinear" = "nonlinear",
  explainsLast = true,
  seconds?: number,
): Promise<StartedAttempt> {
  const identifier = `planets-practice-${mode}-${String(explainsLast)}-${String(seconds)}`;
  const limit =
    seconds === undefined ? "" : `<qti-time-limits max-time="${seconds}"/>`;
  return startAttemptOf(
    planetsWith(
      identifier,
      `<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="${identifier}" title="Planets explained">
  <qti-test-part identifier="P1" navigation-mode="${mode}" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/explained.xml"><qti-item-session-control max-attempts="2" show-feedback="${String(explainsLast)}"/>${limit}</qti-assessment-item-ref>
      <qti-assessment-item-ref identifier="I2" href="items/item-2.xml"/>
      <qti-assessment-item-ref identifier="I3" href="items/item-3.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>`,
      { explained: EXPLAINED },
    ),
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
 * Starts an attempt of {@link LISTENING}, {@link TONE}, and the planets item
 * `I3` in a linear part.
 */
function startListeningAttempt(): Promise<StartedAttempt> {
  return startAttemptOf(
    planetsWith(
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
          new URL(`${OPERATIONS.directory}sounds/tone.wav`, CONTENT),
        ),
      },
    ),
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

/** The seconds of the recording of {@link PLAYED_ONCE}. */
const PLAYED_SECONDS = 60;

/**
 * Starts an attempt of 20 minutes of {@link OLYMPUS}, {@link PLAYED_ONCE}, and
 * {@link SPOKEN}, whose candidate is granted breaks, of `breakSeconds`
 * together where they are given.
 */
export function startAttemptWithBreaks(
  breakSeconds?: number,
): Promise<StartedAttempt> {
  return startAttemptOf(
    planetsWith(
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
        ...RECORDING_MODULE,
      },
    ),
    {
      pnpDocument: pnpDocument(
        "<environment><breaks>true</breaks></environment>",
      ),
      break_seconds: breakSeconds,
    },
  );
}

/** An item whose text has a recording that starts by itself. */
const SOUNDED = `<qti-assessment-item xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="sounded" title="Tone" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="string"/>
  <qti-item-body>
    <audio src="../sounds/tone.wav" autoplay="true"/>
    <p>You hear a <qti-text-entry-interaction response-identifier="RESPONSE"/>.</p>
  </qti-item-body>
</qti-assessment-item>`;

/**
 * Starts an attempt of {@link SOUNDED} whose candidate is granted breaks, and
 * has a screen reader where `hasScreenReader`.
 */
function startSoundedQuestion(
  hasScreenReader: boolean,
): Promise<StartedAttempt> {
  const breaks = "<environment><breaks>true</breaks></environment>";
  return startAttemptOf(
    planetsWith(
      "planets-sounded",
      `<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets-sounded" title="Planets heard">
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="simultaneous">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/sounded.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>`,
      { sounded: SOUNDED },
      {
        "sounds/tone.wav": wave(
          new Uint8Array(PLAYED_SECONDS * SAMPLE_RATE).fill(128),
        ),
      },
    ),
    {
      pnpDocument: pnpDocument(
        hasScreenReader
          ? activated(
              "spoken",
              `<spoken><reading-type>screen-reader</reading-type><link-indication>none</link-indication><typing-echo>none</typing-echo></spoken>${breaks}`,
            )
          : breaks,
      ),
    },
  );
}

/**
 * {@link EXPLAINED} as the item `name` beneath `interaction`, whose response
 * `identifier` is of the base type `type`.
 */
const explainedBeneath = (
  name: string,
  interaction: string,
  identifier: string,
  type: string,
) =>
  EXPLAINED.replace('"explained"', `"${name}"`)
    .replace(
      "<qti-outcome-declaration",
      `<qti-response-declaration identifier="${identifier}" cardinality="single" base-type="${type}"/>$&`,
    )
    .replace("<qti-item-body>", `$&${interaction}`);

/** The interaction of `item`, bound to `response` in place of `bound`. */
const interactionOf = (item: string, bound: string, response: string) =>
  /<qti-item-body>(.*)<\/qti-item-body>/su
    .exec(item)?.[1]
    ?.replace(`"${bound}"`, `"${response}"`) ?? "";

/**
 * Starts an attempt of two questions, each with a hint and answered twice at
 * most: `HEARD` beneath the recording of {@link PLAYED_ONCE}, and `SAID`
 * beneath the task of {@link SPOKEN}, whose answer is `SPEECH`.
 */
function startQuestionsWithHints(): Promise<StartedAttempt> {
  const tries =
    '<qti-item-session-control max-attempts="2" show-feedback="true"/>';
  return startAttemptOf(
    planetsWith(
      "planets-hints",
      `<qti-assessment-test xmlns="http://www.imsglobal.org/xsd/imsqtiasi_v3p0" identifier="planets-hints" title="Planets with hints">
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Planets" visible="true">
      <qti-assessment-item-ref identifier="HEARD" href="items/heard.xml">${tries}</qti-assessment-item-ref>
      <qti-assessment-item-ref identifier="SAID" href="items/said.xml">${tries}</qti-assessment-item-ref>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>`,
      {
        heard: explainedBeneath(
          "heard",
          interactionOf(PLAYED_ONCE, "PLAYS", "PLAYS"),
          "PLAYS",
          "integer",
        ),
        said: explainedBeneath(
          "said",
          interactionOf(SPOKEN, "RESPONSE", "SPEECH"),
          "SPEECH",
          "file",
        ),
      },
      {
        "sounds/tone.wav": wave(
          new Uint8Array(PLAYED_SECONDS * SAMPLE_RATE).fill(128),
        ),
        ...RECORDING_MODULE,
      },
    ),
  );
}

/** The commands, for the configuration of the project. */
export const ATTEMPT_COMMANDS = asCommands({
  releaseStage,
  startAttemptWithBreaks,
  startListeningAttempt,
  startPracticeAttempt,
  startQuestionsWithHints,
  startScheduledAttempt,
  startSoundedQuestion,
  startTimedQuestion,
  startToldQuestion,
  startUnreviewableQuestion,
});

declare module "vitest/browser" {
  interface BrowserCommands {
    releaseStage: typeof releaseStage;
    startAttemptWithBreaks: typeof startAttemptWithBreaks;
    startListeningAttempt: typeof startListeningAttempt;
    startPracticeAttempt: typeof startPracticeAttempt;
    startQuestionsWithHints: typeof startQuestionsWithHints;
    startScheduledAttempt: typeof startScheduledAttempt;
    startSoundedQuestion: typeof startSoundedQuestion;
    startTimedQuestion: typeof startTimedQuestion;
    startToldQuestion: typeof startToldQuestion;
    startUnreviewableQuestion: typeof startUnreviewableQuestion;
  }
}
