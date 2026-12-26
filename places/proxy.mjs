// What stands before the services of a run, as an installation's proxy does:
// HTTPS on one address, a name for each service, each request written down
// with the headers of Safe Exam Browser that it carries.
// node proxy.mjs <certificate.pem> <key.pem> <port> <host>=<port of the service>...
// Where nobody can press anything, SCRIPT names a script that it adds to the
// candidate page while the file TOLD holds an access code; the script gets
// what that file holds, and tells what it sees.
// Where the browser shows its Browser Exam Key to nobody, LISTED is the one
// that the examination lists: a hash of another in a page's headers is
// replaced by its, and one that the page left empty stays empty.
import { createServer } from "node:https";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { request as send } from "node:http";

const { SCRIPT, TOLD, LISTED } = process.env;
const PAGE = "safe-exam-browser-page";
const PAGE_KEY = "safe-exam-browser-request-hash";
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
  if (SCRIPT && request.url === "/places.js") {
    return response.writeHead(200, { "content-type": "text/javascript", "cache-control": "no-store" }).end(readFileSync(SCRIPT));
  }
  if (SCRIPT && request.url === "/places/told") {
    return response.writeHead(200, { "content-type": "application/json", "cache-control": "no-store" }).end(readFileSync(TOLD));
  }
  if (SCRIPT && request.url === "/places/log") {
    let body = "";
    request.on("data", (part) => (body += part));
    request.on("end", () => {
      console.log(new Date(began).toISOString().slice(11, 23), "PAGE", body.slice(0, 1200));
      response.writeHead(204).end();
    });
    return;
  }
  const headers = { ...request.headers, "x-forwarded-for": "127.0.0.1", "x-forwarded-proto": "https" };
  const isPage = SCRIPT && request.method === "GET" && request.url.split("?")[0] === "/candidate/" && JSON.parse(readFileSync(TOLD, "utf8")).code !== undefined;
  if (isPage) {
    delete headers["accept-encoding"];
    delete headers["if-none-match"];
    delete headers["if-modified-since"];
  }
  if (LISTED && headers[PAGE_KEY]) headers[PAGE_KEY] = createHash("sha256").update(headers[PAGE] + LISTED).digest("hex");
  const passed = send(
    { host: "127.0.0.1", port: service, method: request.method, path: request.url, headers },
    (answer) => {
      if (isPage) {
        let page = "";
        answer.setEncoding("utf8").on("data", (part) => (page += part));
        answer.on("end", () => {
          const { "content-length": _, etag: __, ...kept } = answer.headers;
          response.writeHead(answer.statusCode, kept).end(page.replace("<head>", '<head><script src="/places.js"></script>'));
          tell(`${answer.statusCode} with the script`);
        });
        return;
      }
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
