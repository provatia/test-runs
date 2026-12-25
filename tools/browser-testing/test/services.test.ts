import { once } from "node:events";
import { freePort } from "@provatia/browser-testing/ports";
import { expect, test, vi } from "vitest";

import {
  printedLine,
  startService,
  STOP_TIMEOUT_MILLISECONDS,
  stopService,
  waitUntilAnswering,
} from "../src/services.ts";

/** An address nothing listens on. */
const UNANSWERED = "http://127.0.0.1:9/";

test("a service killed by a signal is stopped without waiting", async () => {
  const service = startService(process.execPath, [
    "--eval",
    "setInterval(() => {}, 1000)",
  ]);
  service.child.kill("SIGKILL");
  await once(service.child, "exit");
  await stopService(service);
  expect(service.child.signalCode).toBe("SIGKILL");
});

test("a service that cannot be started fails the wait", async () => {
  const service = startService("/nonexistent/provatia-missing", []);
  await expect(waitUntilAnswering(UNANSWERED, service)).rejects.toThrow(
    new Error("provatia-missing could not be started"),
  );
  await stopService(service);
});

test("a service that exits before it answers fails the wait", async () => {
  const service = startService(process.execPath, ["--eval", "process.exit(3)"]);
  await expect(waitUntilAnswering(UNANSWERED, service)).rejects.toThrow(
    new Error(`${service.name} exited before ${UNANSWERED} answered`),
  );
});

test("the line a service prints with a prefix is read, whatever chunks it arrives in", async () => {
  const service = startService(process.execPath, [
    "--eval",
    `process.stdout.write("starting\\nissu");
     setTimeout(() => process.stdout.write("er: http://127.0.0.1:7/\\nserving\\n"), 50);
     setInterval(() => {}, 1000);`,
  ]);
  try {
    await expect(printedLine(service, "issuer: ")).resolves.toBe(
      "http://127.0.0.1:7/",
    );
  } finally {
    await stopService(service);
  }
});

test("a service that exits without printing the line fails the read", async () => {
  const service = startService(process.execPath, [
    "--eval",
    `process.stdout.write("starting\\n")`,
  ]);
  await expect(printedLine(service, "issuer: ")).rejects.toThrow(
    new Error(`${service.name} exited before printing "issuer: "`),
  );
});

test("a service that cannot be started fails the read", async () => {
  const service = startService("/nonexistent/provatia-missing", []);
  await expect(printedLine(service, "issuer: ")).rejects.toThrow(
    new Error("provatia-missing could not be started"),
  );
});

test("a service that ignores SIGTERM is killed once the stop's deadline passes, and the stop fails", async () => {
  const port = await freePort();
  // Ignores SIGTERM before it answers, so that the stop finds it ignoring.
  const service = startService(process.execPath, [
    "--eval",
    `process.on("SIGTERM", () => {});
     require("node:http").createServer((_, response) => response.end()).listen(${port}, "127.0.0.1");`,
  ]);
  await waitUntilAnswering(`http://127.0.0.1:${port}/`, service);
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    const stopping = stopService(service);
    const stopped = expect(stopping).rejects.toThrow(
      new Error(
        `${service.name} did not exit within ${STOP_TIMEOUT_MILLISECONDS} ms of SIGTERM`,
      ),
    );
    await vi.advanceTimersByTimeAsync(STOP_TIMEOUT_MILLISECONDS);
    await stopped;
    expect(service.child.signalCode).toBe("SIGKILL");
  } finally {
    vi.useRealTimers();
  }
});
