// What stands before the services of a run, as an installation's proxy does:
// HTTPS on one address, a name for each service, each request written down
// with the headers of Safe Exam Browser that it carries.
// node proxy.mjs <certificate.pem> <key.pem> <port> <host>=<port of the service>...
import { createServer } from "node:https";
import { readFileSync } from "node:fs";
import { request as send } from "node:http";

const [certificate, key, port, ...names] = process.argv.slice(2);
const services = Object.fromEntries(names.map((name) => name.split("=")));
const shown = (headers) =>
  Object.entries(headers)
    .filter(([name]) => name.includes("exam-browser") || name.includes("safeexambrowser"))
    .map(([name, value]) => `${name}=${value.length > 70 ? `${value.slice(0, 70)}…` : value}`)
    .join(" ");

createServer({ cert: readFileSync(certificate), key: readFileSync(key) }, (request, response) => {
  const began = Date.now();
  const host = request.headers.host?.split(":")[0] ?? "";
  const service = services[host];
  const tell = (status) =>
    console.log(new Date(began).toISOString().slice(11, 23), status, `${Date.now() - began}ms`, request.method, `${host}${request.url}`.slice(0, 160), shown(request.headers));
  if (service === undefined) {
    response.writeHead(421).end();
    return tell("no such name");
  }
  const passed = send(
    { host: "127.0.0.1", port: service, method: request.method, path: request.url, headers: { ...request.headers, "x-forwarded-for": "127.0.0.1", "x-forwarded-proto": "https" } },
    (answer) => {
      response.writeHead(answer.statusCode, answer.headers);
      answer.pipe(response);
      answer.on("end", () => tell(answer.statusCode));
    },
  );
  passed.on("error", (error) => {
    tell(String(error));
    if (!response.headersSent) response.writeHead(502);
    response.end();
  });
  response.on("close", () => {
    if (!response.writableEnded) {
      tell("left by the client");
      passed.destroy();
    }
  });
  request.pipe(passed);
}).listen(Number(port), "127.0.0.1", () => console.log("listening"));
