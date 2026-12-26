// A learning platform and a tool on two sites, with as little as a login of
// LTI 1.3 needs: which cookie of the login comes back with the launch, in a
// frame of the learning platform and at the top of a tab, and what else a page
// of the tool keeps there. node server.mjs <certificate chain> <key> <port>
import { createServer } from "node:https";
import { readFileSync } from "node:fs";
const [chain, key, port] = process.argv.slice(2);
const school = `https://moodle.campus.test:${port}`;
const tool = `https://lti.provatia.test:${port}`;
/** What follows the name, the value, the path, and the age, as `state_cookie` of the tool writes it, and without its last word. */
const attributes = {
  partitioned: "HttpOnly; SameSite=None; Secure; Partitioned",
  unpartitioned: "HttpOnly; SameSite=None; Secure",
};
/** What a page of the tool finds in its place, told to the server. */
const kept = `<script>(async () => {
  const told = {};
  const attempt = async (name, act) => { try { told[name] = await act(); } catch (error) { told[name] = error.name + ": " + error.message; } };
  await attempt("localStorage", () => { localStorage.setItem("places", "1"); return localStorage.getItem("places"); });
  await attempt("indexedDB", () => new Promise((done, fail) => { const open = indexedDB.open("places"); open.onsuccess = () => done("opens"); open.onerror = () => fail(open.error); }));
  await attempt("storage access", async () => (document.hasStorageAccess ? String(await document.hasStorageAccess()) : "no interface"));
  await attempt("microphone allowed", () => document.featurePolicy?.allowsFeature("microphone") ?? "no interface");
  await fetch("/told" + location.search, { method: "POST", body: JSON.stringify(told) });
})()</script>`;
createServer({ cert: readFileSync(chain), key: readFileSync(key) }, async (request, response) => {
  const url = new URL(request.url, `https://${request.headers.host}`);
  const way = url.searchParams.get("way") ?? "partitioned";
  const page = (body) =>
    response.writeHead(200, { "content-type": "text/html; charset=utf-8", "cache-control": "no-store" }).end(`<!doctype html><html lang="en"><title>${url.hostname}</title>${body}`);
  const place = request.headers["sec-fetch-dest"] ?? "?";
  const browser = /(Firefox|Edg|Chrome|Version)\/[\d.]+( Mobile\/\w+)?/.exec(request.headers["user-agent"] ?? "")?.[0];
  if (url.hostname === "moodle.campus.test") {
    if (url.pathname === "/frame") return page(`<h1>In a frame, ${way}</h1><iframe width="700" height="300" allow="microphone *; autoplay *" src="${tool}/login?way=${way}"></iframe>`);
    if (url.pathname === "/top") return page(`<h1>At the top, ${way}</h1><script>setTimeout(() => (location.href = "${tool}/login?way=${way}"), 300)</script>`);
    if (url.pathname === "/authorize") return page(`<form method="post" action="${tool}/launch?way=${way}"><input name="state" value="0f"></form><script>document.forms[0].submit()</script>`);
  } else {
    if (url.pathname === "/login") {
      console.log(`login   ${way} to ${place} in ${browser}`);
      return response.writeHead(302, { location: `${school}/authorize?way=${way}`, "set-cookie": `__Host-provatia_lti_state_${way}=1; Path=/; Max-Age=600; ${attributes[way]}` }).end();
    }
    if (url.pathname === "/launch") {
      const came = (request.headers.cookie ?? "").includes(`__Host-provatia_lti_state_${way}=1`);
      console.log(`launch  ${way} to ${place} in ${browser}: ${came ? "the cookie came" : "NO COOKIE"} (${request.headers.cookie ?? "none at all"}), origin ${request.headers.origin}`);
      return page(`<h2>${came ? "The cookie came" : "No cookie came"}: ${way}</h2>${kept}`);
    }
    if (url.pathname === "/told") {
      let body = "";
      for await (const part of request) body += part;
      console.log(`page    ${way} in ${browser}: ${body}`);
      return response.writeHead(204).end();
    }
  }
  return response.writeHead(404).end();
}).listen(Number(port), () => console.log(`serves ${school} and ${tool}`));
