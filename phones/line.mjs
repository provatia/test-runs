// The line between a phone and the proxy, at port 443, which a scenario makes
// slow, silent, or dead by a request to 127.0.0.1:9999/set?mode=…:
//   pass    everything goes through, after `delay` ms each way, at `rate` bytes a second
//   cut     open connections are reset, and new ones are too
//   hang    connections are taken, and nothing goes through any more, as where a phone has a signal and no network
// `host` names the one to which it applies, kernel or exams; without it, both.
// What the platform asks the kernel by the same name goes through all the same.
import http from "node:http";
import net from "node:net";

const HOSTS = ["kernel", "exams"];
const state = Object.fromEntries(
  HOSTS.map((host) => [host, { mode: "pass", delay: 0, rate: 0 }]),
);
const connections = new Set();
const log = (...words) => console.log(new Date().toISOString(), ...words);
// One connection that breaks takes none of the others with it.
process.on("uncaughtException", (error) => {
  log(String(error), error.stack);
  if (error.syscall === "listen") process.exit(1);
});

const stateOf = (host) => (host === "platform" ? FREE : state[host]);

// One line of `rate` for all connections of a host, each way.
const free = {};
function paced(host, way, bytes) {
  const { delay, rate } = stateOf(host);
  if (rate === 0) return delay;
  const key = `${host}${way}`;
  const now = Date.now();
  const at = Math.max(now, free[key] ?? 0) + (bytes / rate) * 1000;
  free[key] = at;
  return at - now + delay;
}

/** Whether the first bytes of a connection are a browser's, which offers compressed certificates (extension 27), as the platform's TLS does not. */
function isOfBrowser(hello) {
  try {
    let at = 5 + 4 + 2 + 32;
    at += 1 + hello[at];
    at += 2 + hello.readUInt16BE(at);
    at += 1 + hello[at];
    const end = Math.min(at + 2 + hello.readUInt16BE(at), hello.length - 3);
    for (at += 2; at < end; at += 4 + hello.readUInt16BE(at + 2)) if (hello.readUInt16BE(at) === 27) return true;
    return false;
  } catch {
    return true;
  }
}
const FREE = { mode: "pass", delay: 0, rate: 0 };

const PART = 1460 * 4;

function carry(connection, from, to, way) {
  // Each part leaves at its time, and in its order.
  const held = [];
  let last = 0;
  let waiting = 0;
  let ended = false;
  const finish = () => {
    if (ended && held.length === 0 && waiting === 0 && !to.destroyed) to.end();
  };
  const send = () => {
    if (stateOf(connection.host).mode === "hang") return;
    while (held.length > 0) {
      const part = held.shift();
      const at = Math.max(last, Date.now() + paced(connection.host, way, part.length));
      last = at;
      waiting += 1;
      setTimeout(() => {
        waiting -= 1;
        if (stateOf(connection.host).mode === "hang") held.unshift(part);
        else if (!to.destroyed) to.write(part);
        finish();
      }, at - Date.now());
    }
  };
  connection.wake.push(send);
  from.on("data", (chunk) => {
    for (let at = 0; at < chunk.length; at += PART) {
      held.push(chunk.subarray(at, at + PART));
    }
    send();
  });
  from.on("end", () => {
    ended = true;
    finish();
  });
}

const take = (phone) => {
    phone.on("error", () => {});
    // A browser's first record is longer than one packet, and its extensions stand in any order.
    let hello = Buffer.alloc(0);
    phone.on("data", function gather(chunk) {
      hello = Buffer.concat([hello, chunk]);
      if (hello.length < 5 || hello.length < 5 + hello.readUInt16BE(3)) return;
      phone.off("data", gather);
      const text = hello.toString("latin1");
      const host = isOfBrowser(hello)
        ? (HOSTS.find((name) => text.includes(`${name}.sekolah.test`)) ?? "exams")
        : "platform";
      if (stateOf(host).mode === "cut") {
        phone.resetAndDestroy();
        return;
      }
      phone.pause();
      const proxy = net.connect(Number(process.env.LINE_TO ?? 9443), "127.0.0.1");
      const connection = { host, phone, proxy, wake: [] };
      connections.add(connection);
      carry(connection, phone, proxy, "up");
      carry(connection, proxy, phone, "down");
      phone.unshift(hello);
      phone.resume();
      const gone = () => {
        connections.delete(connection);
        phone.destroy();
        proxy.destroy();
      };
      for (const socket of [phone, proxy]) {
        socket.setNoDelay(true);
        socket.on("error", gone);
        socket.on("close", gone);
      }
    });
};
// Each address by itself, since a machine may hold the port at another.
for (const address of process.argv.slice(2)) {
  net.createServer(take).listen(Number(process.env.LINE_PORT ?? 443), address, () => log("the line stands at", address));
}

http
  .createServer((request, response) => {
    const url = new URL(request.url, "http://line");
    if (url.pathname === "/set") {
      const { host, mode = "pass", delay = 0, rate = 0 } = Object.fromEntries(
        url.searchParams,
      );
      for (const name of host ? [host] : HOSTS) {
        state[name] = { mode, delay: Number(delay), rate: Number(rate) };
      }
      for (const connection of [...connections]) {
        if (stateOf(connection.host).mode === "cut") {
          connection.phone.resetAndDestroy();
          connection.proxy.destroy();
        } else {
          for (const wake of connection.wake) wake();
        }
      }
      log(JSON.stringify(state));
    }
    response.end(JSON.stringify({ state, connections: connections.size }));
  })
  .listen(9999, "127.0.0.1");
