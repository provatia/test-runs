/**
 * Ports of the loopback interface: a free one for a server a test starts,
 * and the one a server listens on.
 */
import { once } from "node:events";
import { connect, createServer, type Server } from "node:net";

/** The port `server`, which listens on TCP, listens on. */
export function listeningPort(server: Server): number {
  const address = server.address();
  if (address === null || typeof address === "string") {
    throw new TypeError("a server listening on TCP has a port");
  }
  return address.port;
}

/**
 * A port of the loopback interface on which nothing listens, for a server
 * that is told its port before it starts. The system gives it to nobody who
 * asks for any port, as `free_address` of `provatia-service-testing` says:
 * a connection of it was closed first on its own side.
 */
export async function freePort(): Promise<number> {
  const server = createServer((accepted) => accepted.end());
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const port = listeningPort(server);
  await once(connect(port, "127.0.0.1").resume(), "close");
  server.close();
  await once(server, "close");
  return port;
}
