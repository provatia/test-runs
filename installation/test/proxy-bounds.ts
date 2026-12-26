/**
 * Fails unless the proxy of installation/compose.proxy.yaml bounds
 * what docs/installing.md, "In front of the services", says it bounds. Run as
 * `node installation/test/proxy-bounds.ts <port> <domain> <certificate file>`,
 * with the proxy's HTTPS port on this computer.
 */
import assert from "node:assert/strict";
import { once } from "node:events";
import { readFileSync } from "node:fs";
import {
  type ClientHttp2Session,
  type ClientHttp2Stream,
  connect,
} from "node:http2";
import { connect as connectTls } from "node:tls";

const REQUESTS_IN_PROGRESS = 2000;
const LOOKUPS_AT_ONCE = 11;
const PASSWORDS_AT_ONCE = 60;
const SIGN_INS = 500;
// Below the streams nginx lets one connection hold, 128 by default.
const REQUESTS_OF_A_CONNECTION = 100;

const [port = "", domain = "", certificateFile = ""] = process.argv.slice(2);
assert(
  port && domain && certificateFile,
  "the port, the domain, and the certificate file are needed",
);
const ca = readFileSync(certificateFile);
const sessions: ClientHttp2Session[] = [];

function open(service: string): ClientHttp2Session {
  const servername = `${service}.${domain}`;
  const session = connect(`https://${servername}`, {
    createConnection: () =>
      connectTls({
        host: "127.0.0.1",
        port: Number(port),
        servername,
        ca,
        ALPNProtocols: ["h2"],
      }),
  });
  sessions.push(session);
  return session;
}

function status(stream: ClientHttp2Stream): Promise<number | undefined> {
  return new Promise((resolve, reject) => {
    stream.on("response", (headers) => {
      resolve(headers[":status"]);
      stream.resume();
    });
    stream.on("error", reject);
  });
}

async function get(service: string, path: string): Promise<number | undefined> {
  return await status(open(service).request({ ":path": path }));
}

/**
 * The statuses of `count` requests sent at once, each of which posts `body`
 * to `path` of the assessment platform.
 */
async function post(
  count: number,
  path: string,
  body: Readonly<Record<string, string>>,
): Promise<(number | undefined)[]> {
  const statuses: Promise<number | undefined>[] = [];
  while (statuses.length < count) {
    const session = open("exams");
    const requests = Math.min(
      REQUESTS_OF_A_CONNECTION,
      count - statuses.length,
    );
    for (let index = 0; index < requests; index += 1) {
      const stream = session.request({
        ":method": "POST",
        ":path": path,
        "content-type": "application/json",
      });
      stream.end(JSON.stringify(body));
      statuses.push(status(stream));
    }
  }
  return await Promise.all(statuses);
}

/** Opens requests whose bodies never end, and returns once the proxy has read each. */
async function hold(
  service: string,
  count: number,
): Promise<ClientHttp2Stream[]> {
  const streams: ClientHttp2Stream[] = [];
  while (streams.length < count) {
    const session = open(service);
    await once(session, "connect");
    const requests = Math.min(REQUESTS_OF_A_CONNECTION, count - streams.length);
    for (let index = 0; index < requests; index += 1) {
      const stream = session.request(
        { ":method": "POST", ":path": "/health/live" },
        { endStream: false },
      );
      stream.on("response", (headers) => {
        assert.fail(
          `a request within the bound was answered ${String(headers[":status"])}`,
        );
      });
      streams.push(stream);
    }
    // The proxy answers a ping after the frames that came before it.
    await new Promise<void>((resolve, reject) => {
      session.ping((error) => {
        if (error) reject(error);
        else resolve();
      });
    });
  }
  return streams;
}

for (const service of ["kernel", "lti", "exams"]) {
  assert.equal(
    await get(service, "/health/live"),
    200,
    `${service} answers through the proxy`,
  );
}

await hold("kernel", REQUESTS_IN_PROGRESS - 1);
assert.equal(
  await get("kernel", "/health/live"),
  200,
  "the last request within the bound is let through",
);
await hold("kernel", 1);
assert.equal(
  await get("kernel", "/health/live"),
  429,
  "a request beyond the bound is refused",
);
assert.notEqual(
  await get("kernel", "/v1/assets/none/none/none"),
  429,
  "a file is not counted",
);
assert.equal(
  await get("exams", "/health/live"),
  200,
  "each service has a bound of its own",
);

const lookups = await Promise.all(
  Array.from({ length: 2 * LOOKUPS_AT_ONCE }, () =>
    get("exams", "/v1/reports/0000"),
  ),
);
const refused = lookups.filter((answer) => answer === 429).length;
// One more passes for each second the lookups take.
assert(
  refused > 0 && refused <= LOOKUPS_AT_ONCE,
  `${refused} of ${lookups.length} lookups at once were refused`,
);

const signIns = await post(SIGN_INS, "/v1/sign-in", {
  email_address: "nobody@example.org",
  password: "the password of nobody",
  code: "000000",
});
const refusedSignIns = signIns.filter((answer) => answer === 429).length;
// One more passes for each half second the sign-ins take.
assert(
  refusedSignIns >= 400 && refusedSignIns <= SIGN_INS - PASSWORDS_AT_ONCE,
  `${refusedSignIns} of ${SIGN_INS} sign-ins at once were refused`,
);
const entered = await post(PASSWORDS_AT_ONCE, "/v1/entry", {
  access_code: "the code of nobody",
});
assert(
  !entered.includes(429),
  "a candidate's access code is not counted with the sign-ins of their address",
);

for (const session of sessions) session.destroy();
