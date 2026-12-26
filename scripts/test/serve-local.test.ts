import { spawn } from "node:child_process";
import { once } from "node:events";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { expect, onTestFinished, test } from "vitest";

import { ROOT } from "../lib/workspace.ts";

test.each(["kernel", "page", "platform"])(
  "a local start is refused where the port of its %s is taken, and leaves every log",
  async (service) => {
    const server = createServer((_, response) => {
      response.end();
    }).listen(0, "127.0.0.1");
    // What the script starts next needs files that this checkout lacks.
    const root = mkdtempSync(join(tmpdir(), "provatia-start-"));
    onTestFinished(() => {
      server.close();
      rmSync(root, { recursive: true });
    });
    cpSync(join(ROOT, "scripts"), join(root, "scripts"), { recursive: true });
    await once(server, "listening");
    const taken = (server.address() as AddressInfo).port;
    // Nothing listens on the first three.
    const ports = { kernel: 1, page: 2, platform: 3, [service]: taken };
    const logs = [
      `target/provatia-kernel-${ports.kernel}.log`,
      `target/provatia-platform-${ports.platform}.log`,
    ].map((log) => join(root, log));
    mkdirSync(join(root, "target"));
    for (const log of logs) {
      writeFileSync(log, "a line\n");
    }

    const start = spawn("bash", ["scripts/serve-local.sh"], {
      cwd: root,
      stdio: ["ignore", "ignore", "pipe"],
      env: {
        PATH: process.env["PATH"],
        PROVATIA_LISTEN_ADDRESS: `127.0.0.1:${ports.kernel}`,
        PROVATIA_PAGE_PORT: `${ports.page}`,
        PROVATIA_PLATFORM_LISTEN_ADDRESS: `127.0.0.1:${ports.platform}`,
      },
    });
    let errors = "";
    start.stderr.setEncoding("utf8").on("data", (text: string) => {
      errors += text;
    });
    const [status] = (await once(start, "close")) as [number | null];

    expect(errors).toMatch(new RegExp(`^http://127.0.0.1:${taken}/? is taken`));
    expect(status).toBe(1);
    expect(logs.map((log) => readFileSync(log, "utf8"))).toEqual([
      "a line\n",
      "a line\n",
    ]);
  },
);
