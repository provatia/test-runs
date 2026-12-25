/**
 * Starting, awaiting, and stopping the processes a test runs, such as the
 * services a suite in a browser tests, and reading what they print.
 */
import {
  type ChildProcess,
  type ChildProcessByStdio,
  spawn,
} from "node:child_process";
import { on, once } from "node:events";
import { appendFileSync } from "node:fs";
import { basename, join } from "node:path";
import type { Readable } from "node:stream";

/**
 * The variable naming the directory a Playwright run keeps its services'
 * logs in, which `service-logs.ts` sets.
 */
export const LOG_DIRECTORY_VARIABLE = "PROVATIA_SERVICE_LOGS";

/** How long one request for a service's readiness may take. */
const REQUEST_TIMEOUT_MILLISECONDS = 5000;

/** How long a service may take to answer once started. */
const START_TIMEOUT_MILLISECONDS = 60_000;

/**
 * How long a service may take to exit after `SIGTERM`: it lets the requests
 * in progress finish first, and a waiting request of the kernel lasts up to
 * 55 s.
 */
export const STOP_TIMEOUT_MILLISECONDS = 60_000;

/** A process started by {@link startService}. */
export interface Service {
  readonly name: string;
  readonly child: ChildProcessByStdio<null, Readable, null>;
  /** Why the process could not be started, once `spawn` reports it. */
  startError: Error | undefined;
}

/** Whether `child` has exited, with a status or by a signal. */
function hasExited(child: ChildProcess): boolean {
  return child.exitCode !== null || child.signalCode !== null;
}

/**
 * Keeps `text`, which the service `name` printed, in the run's log of it;
 * prints it where no run keeps logs.
 */
export function keepLog(name: string, text: string): void {
  const directory = process.env[LOG_DIRECTORY_VARIABLE];
  if (directory === undefined) {
    process.stdout.write(text);
  } else {
    appendFileSync(join(directory, `${name}.log`), text);
  }
}

/**
 * Starts the executable at `path` with `args` and the environment `env`.
 * What it prints to its standard output is kept as {@link keepLog} says, and
 * {@link printedLine} reads it too; its standard error is this process's.
 */
export function startService(
  path: string,
  args: readonly string[],
  env: NodeJS.ProcessEnv = process.env,
): Service {
  const name = basename(path);
  const child = spawn(path, args, {
    env,
    stdio: ["inherit", "pipe", "inherit"],
  });
  // Read as text, so that a character split between chunks stays whole.
  child.stdout.setEncoding("utf8");
  child.stdout.on("data", (text: string) => {
    keepLog(name, text);
  });
  const service: Service = {
    name,
    child,
    startError: undefined,
  };
  // `spawn` reports a process it cannot start, such as a missing
  // executable, with this event; `waitUntilAnswering` and `printedLine`
  // throw it.
  child.once("error", (error) => {
    service.startError = error;
  });
  return service;
}

/**
 * The rest of the first line `service` prints to its standard output that
 * starts with `prefix`, waiting for up to a minute; throws when the service
 * could not be started, or exited before printing it.
 */
export async function printedLine(
  service: Service,
  prefix: string,
): Promise<string> {
  const deadline = AbortSignal.timeout(START_TIMEOUT_MILLISECONDS);
  const chunks = on(service.child.stdout, "data", {
    close: ["end"],
    signal: deadline,
  }) as AsyncIterableIterator<[string]>;
  let pending = "";
  try {
    for await (const [chunk] of chunks) {
      const lines = (pending + chunk).split("\n");
      pending = lines.pop() ?? "";
      const found = lines.find((line) => line.startsWith(prefix));
      if (found !== undefined) {
        return found.slice(prefix.length);
      }
    }
  } catch (error) {
    if (!deadline.aborted) {
      throw error;
    }
    throw new Error(`${service.name} printed no line starting "${prefix}"`, {
      cause: error,
    });
  }
  if (service.startError !== undefined) {
    throw new Error(`${service.name} could not be started`, {
      cause: service.startError,
    });
  }
  throw new Error(`${service.name} exited before printing "${prefix}"`);
}

/**
 * Waits until `url` answers successfully, for up to a minute; throws when
 * `service`, which serves it, could not be started or exited.
 */
export async function waitUntilAnswering(
  url: string,
  service: Service,
): Promise<void> {
  const deadline = Date.now() + START_TIMEOUT_MILLISECONDS;
  for (;;) {
    if (service.startError !== undefined) {
      throw new Error(`${service.name} could not be started`, {
        cause: service.startError,
      });
    }
    if (hasExited(service.child)) {
      throw new Error(`${service.name} exited before ${url} answered`);
    }
    try {
      const response = await fetch(url, {
        signal: AbortSignal.timeout(REQUEST_TIMEOUT_MILLISECONDS),
      });
      if (response.ok) {
        return;
      }
    } catch {
      // Not listening yet.
    }
    if (Date.now() > deadline) {
      throw new Error(`${url} did not answer`);
    }
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
}

/**
 * Stops `service` with `SIGTERM` and waits until it has exited. A service
 * still running {@link STOP_TIMEOUT_MILLISECONDS} later is killed with
 * `SIGKILL`, and the stop then throws, naming it.
 */
export async function stopService({
  name,
  child,
  startError,
}: Service): Promise<void> {
  if (startError !== undefined || hasExited(child)) {
    return;
  }
  const exited = once(child, "exit");
  const timer = setTimeout(() => {
    child.kill("SIGKILL");
  }, STOP_TIMEOUT_MILLISECONDS);
  child.kill("SIGTERM");
  await exited;
  clearTimeout(timer);
  if (child.signalCode === "SIGKILL") {
    throw new Error(
      `${name} did not exit within ${STOP_TIMEOUT_MILLISECONDS} ms of SIGTERM`,
    );
  }
}
