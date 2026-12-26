/**
 * What listening asks for: `node media.ts <experiment>`.
 *
 * - `plays`: plays of a recording, each counted as a candidate starts it,
 *   beside saves at the same rate.
 * - `recordings`: the bytes of a recording, as fast as one instance sends
 *   them.
 */
import { randomBytes } from "node:crypto";
import { join } from "node:path";

import {
  itemResources,
  manifestDocument,
  packageOf,
  QTI,
} from "../performance/lib/generated-test.ts";
import { prepareTenant, send } from "../performance/lib/kernel.ts";
import {
  addresses,
  FILES,
  limit,
  load,
  measured,
  print,
  readLines,
  rounded,
  say,
  startAttempts,
  up,
  writeLines,
} from "./lib.ts";

/** The bytes of a recording of three minutes at 128 kbit/s. */
const BYTES = 2_880_000;

const item = `<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-item ${QTI}
    identifier="listening" title="Listening" adaptive="false" time-dependent="false">
  <qti-response-declaration identifier="RESPONSE" cardinality="single" base-type="identifier">
    <qti-correct-response>
      <qti-value>ChoiceA</qti-value>
    </qti-correct-response>
  </qti-response-declaration>
  <qti-response-declaration identifier="PLAYS" cardinality="single" base-type="integer"/>
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-item-body>
    <qti-media-interaction response-identifier="PLAYS" autostart="false" max-plays="0"><audio src="../media/1.mp3" controls="controls"/></qti-media-interaction>
    <qti-choice-interaction response-identifier="RESPONSE" max-choices="1">
      <qti-simple-choice identifier="ChoiceA">Answer A</qti-simple-choice>
      <qti-simple-choice identifier="ChoiceB">Answer B</qti-simple-choice>
    </qti-choice-interaction>
  </qti-item-body>
  <qti-response-processing template="https://purl.imsglobal.org/spec/qti/v3p0/rptemplates/match_correct.xml"/>
</qti-assessment-item>
`;

const test = `<?xml version="1.0" encoding="UTF-8"?>
<qti-assessment-test ${QTI}
    identifier="listening-test" title="Listening">
  <qti-outcome-declaration identifier="SCORE" cardinality="single" base-type="float"/>
  <qti-test-part identifier="P1" navigation-mode="nonlinear" submission-mode="individual">
    <qti-assessment-section identifier="S1" title="Items" visible="true">
      <qti-assessment-item-ref identifier="I1" href="items/1.xml"/>
    </qti-assessment-section>
  </qti-test-part>
</qti-assessment-test>
`;

/** A delivery of a test of one item that plays a recording. */
async function prepareListening() {
  const { credential } = await prepareTenant();
  const resources = `    <resource identifier="test" type="imsqti_test_xmlv3p0" href="test.xml">
      <file href="test.xml"/>
      <dependency identifierref="item-1"/>
    </resource>
${itemResources(1).replace("</resource>", '<file href="media/1.mp3"/></resource>')}`;
  const imported = await send(
    credential,
    "POST",
    "/v1/packages",
    packageOf([
      ["imsmanifest.xml", manifestDocument(resources)],
      ["test.xml", test],
      ["items/1.xml", item],
      ["media/1.mp3", randomBytes(BYTES)],
    ]),
  );
  const [{ id, version }] = imported["tests"] as [
    { id: string; version: number },
  ];
  const delivery = await send(credential, "POST", "/v1/deliveries", {
    test: id,
    test_version: version,
  });
  return { credential, delivery: delivery["id"] as string };
}

const WATCHED = ["kernel-1", "postgres"];

async function prepared(count: number) {
  await up(["kernel-1"]);
  for (const service of WATCHED) {
    await limit(service, { cpus: 4, cpuset: "0-3" });
  }
  const kernel = await addresses("kernel-1");
  const attempts = await startAttempts(await prepareListening(), count, kernel);
  await limit("kernel-1", { cpus: 0.5, cpuset: "0" });
  await limit("postgres", { cpus: 1.5, cpuset: "1-2" });
  return { kernel, attempts };
}

type Kept = { id: string; token: string; item: string; revision: number };

/** Saves and plays by turns, at the same rate, on the same attempts. */
async function plays(): Promise<void> {
  const { kernel, attempts } = await prepared(3000);
  const rate = 200;
  let revision = 0;
  for (let round = 0; round < 6; round += 1) {
    const playing = round % 2 === 1;
    const input = writeLines(
      join(FILES, `round-${String(round)}.jsonl`),
      readLines<Kept>(attempts).map(({ id, token, item: key }) => ({
        method: "POST",
        path: `/v1/attempts/${id}/items/${key}/${playing ? "plays" : "responses"}`,
        bearer: token,
        body: {
          save: `round-${String(round)}`,
          revision,
          ...(playing
            ? { response: "PLAYS" }
            : { responses: { RESPONSE: { base: { identifier: "ChoiceA" } } } }),
        },
      })),
    );
    revision += 1;
    const { result, used } = await measured(WATCHED, () =>
      load({ mode: "requests", kernel, rate, input }, "3"),
    );
    const { answers } = result;
    const cpu = (service: string) =>
      (used[service] as { cpu_seconds: number }).cpu_seconds;
    print(playing ? "plays" : "saves", {
      round,
      answers,
      kernel_ms_each: rounded((cpu("kernel-1") * 1000) / 3000, 3),
      database_ms_each: rounded((cpu("postgres") * 1000) / 3000, 3),
    });
  }
}

/** The recording, whole, on ever more connections. */
async function recordings(): Promise<void> {
  const { kernel, attempts } = await prepared(10);
  const [address = ""] = kernel;
  const [first] = readLines<Kept>(attempts);
  const viewed = await fetch(
    `http://${address}/v1/attempts/${first?.id ?? ""}/item`,
    { headers: { authorization: `Bearer ${first?.token ?? ""}` } },
  ).then((answer) => answer.json() as Promise<{ markup: string }>);
  const [path = ""] = /\/v1\/assets\/[^"]*1\.mp3/.exec(viewed.markup) ?? [];
  say(`the recording is at ${path === "" ? "no address" : "its address"}`);
  for (const connections of [1, 8, 64, 500]) {
    const count = connections === 1 ? 50 : 400;
    const input = writeLines(
      join(FILES, `recordings-${String(connections)}.jsonl`),
      Array.from({ length: count }, () => ({
        method: "GET",
        path,
        bearer: first?.token,
      })),
    );
    const { result, seconds, used } = await measured(WATCHED, () =>
      load(
        { mode: "requests", kernel, connections, input, timeout_seconds: 300 },
        "3",
      ),
    );
    const megabytes = (count * BYTES) / 1e6;
    const { cpu_seconds: cpu } = used["kernel-1"] as { cpu_seconds: number };
    print("recordings", {
      connections,
      megabytes_a_second: rounded(megabytes / seconds, 1),
      recordings_a_second: rounded(count / seconds, 1),
      kernel_ms_a_megabyte: rounded((cpu * 1000) / megabytes, 3),
      answers: result.answers,
      load_cpus: rounded(result.own_cpu_seconds / seconds, 2),
      used,
    });
  }
}

const EXPERIMENTS: Readonly<Record<string, () => Promise<void>>> = {
  plays,
  recordings,
};

const [name = ""] = process.argv.slice(2);
const experiment = EXPERIMENTS[name];
if (experiment === undefined) {
  throw new Error(`there are ${Object.keys(EXPERIMENTS).join(", ")}`);
}
await experiment();
say(`${name} ended`);
