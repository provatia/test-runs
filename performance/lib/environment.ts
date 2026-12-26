/**
 * The two reference environments, each run by Docker Compose from
 * `environment/compose.yaml`: started new for each check, held to the limits
 * the specs state, and removed with its data.
 */
import { execFile } from "node:child_process";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

import type { Measurement } from "./check.ts";

/** The environment of the kernel, or of the assessment platform. */
export type Environment = "kernel" | "platform";

/** The services as the host reaches them. */
export const ADDRESSES = {
  "kernel-1": "http://127.0.0.1:8181",
  "kernel-2": "http://127.0.0.1:8182",
  platform: "http://127.0.0.1:8183",
  "platform-2": "http://127.0.0.1:8184",
} as const;

/** A service that answers requests. */
export type Service = keyof typeof ADDRESSES;

/** The arguments of `docker` that address the environment. */
export const COMPOSE = [
  "compose",
  "--progress=quiet",
  "--file",
  fileURLToPath(new URL("../environment/compose.yaml", import.meta.url)),
];

/** The services that start each environment, with what they depend on. */
const SERVICES: Readonly<Record<Environment, readonly Service[]>> = {
  kernel: ["kernel-1", "kernel-2"],
  platform: ["kernel-1", "kernel-2", "platform", "platform-2"],
};

/** The CPUs that a container is pinned to, how many it may use, and its MiB. */
type Limits = readonly [cpus: string, cpuLimit: number, mebibytes: number];

/** The CPUs of the database of the kernel, at most. */
export const MAX_DATABASE_CPUS = 1.5;

/** The limits that both specs state, of the containers of each environment. */
const KERNEL_LIMITS: Readonly<Record<string, Limits>> = {
  postgres: ["1-2", MAX_DATABASE_CPUS, 1024],
  "kernel-1": ["0", 0.5, 640],
  "kernel-2": ["0", 0.5, 640],
};
const LIMITS: Readonly<Record<Environment, Readonly<Record<string, Limits>>>> =
  {
    kernel: KERNEL_LIMITS,
    platform: {
      ...KERNEL_LIMITS,
      platform: ["3", 0.5, 256],
      "platform-2": ["1-2", 0.5, 256],
      "platform-postgres": ["3", 0.5, 512],
    },
  };

/** The CPUs of the container runtime. */
const RUNTIME_CPUS = 4;

/** The in-memory filesystem of PostgreSQL's write-ahead log, in KiB. */
const WRITE_AHEAD_LOG_KIBIBYTES = 256 * 1024;

const COMMAND_TIMEOUT_MILLISECONDS = 30_000;
const START_TIMEOUT_MILLISECONDS = 300_000;

/** The images' build, which compiles the workspace in release mode. */
const BUILD_TIMEOUT_MILLISECONDS = 3_600_000;

/** What `docker` with `args` prints, given `input` on its standard input. */
export async function docker(
  args: readonly string[],
  { input = "", timeout = COMMAND_TIMEOUT_MILLISECONDS } = {},
): Promise<string> {
  const running = promisify(execFile)("docker", args, { timeout });
  running.child.stdin?.end(input);
  return (await running).stdout.trim();
}

/** What `docker compose` with `args` prints on the environment. */
export function compose(
  args: readonly string[],
  options: { readonly input?: string; readonly timeout?: number } = {},
): Promise<string> {
  return docker([...COMPOSE, ...args], options);
}

/**
 * The rows that `sql` returns on the database of the kernel, or of the
 * assessment platform, each a list of its columns.
 */
export async function query(
  sql: string,
  service: "postgres" | "platform-postgres" = "postgres",
): Promise<string[][]> {
  const output = await compose([
    ...["exec", "-T", service, "psql", "--username=provatia"],
    ...["--no-align", "--tuples-only", "--quiet", "--command", sql],
  ]);
  return output.split("\n").map((row) => row.split("|"));
}

/** Builds the images of every service. */
export async function build(): Promise<void> {
  await compose(["build", "--quiet", "migrate", "platform-migrate"], {
    timeout: BUILD_TIMEOUT_MILLISECONDS,
  });
}

/** Starts `environment`, and returns once each of its services is ready. */
export async function start(environment: Environment): Promise<void> {
  const services = SERVICES[environment];
  await compose(["up", "--detach", "--no-build", ...services], {
    timeout: START_TIMEOUT_MILLISECONDS,
  });
  const deadline = Date.now() + START_TIMEOUT_MILLISECONDS;
  for (const service of services) {
    const ready = () =>
      fetch(`${ADDRESSES[service]}/health/ready`, {
        signal: AbortSignal.timeout(COMMAND_TIMEOUT_MILLISECONDS),
      }).then(
        ({ ok }) => ok,
        // It does not listen yet.
        () => false,
      );
    while (!(await ready())) {
      if (Date.now() > deadline) {
        throw new Error(`${service} was not ready in time`);
      }
      await sleep(500);
    }
  }
}

/**
 * Removes the environment that runs, if one does, with its data, and with the
 * load that a killed run left going: Compose counts what it ran once among
 * the orphans.
 */
export async function remove(): Promise<void> {
  await compose(["down", "--volumes", "--remove-orphans", "--timeout", "5"], {
    timeout: START_TIMEOUT_MILLISECONDS,
  });
}

/**
 * Whether what runs is `environment` as its spec states it:
 * `kernel/performance#Limits of the running environment`, or
 * `platform/performance#Limits of the running environment`.
 */
export async function measureLimits(
  environment: Environment,
): Promise<Measurement> {
  const expected = [`runtime ${String(RUNTIME_CPUS)} CPUs`];
  const found = [
    `runtime ${await docker(["info", "--format", "{{.NCPU}}"])} CPUs`,
  ];
  const describe = (name: string, [cpus, cpuLimit, mebibytes]: Limits) =>
    `${name} ${String(cpuLimit)} of CPU ${cpus}, ${String(mebibytes)} MiB`;
  for (const [service, limits] of Object.entries(LIMITS[environment])) {
    expected.push(describe(service, limits));
    const id = await compose(["ps", "--quiet", service]);
    const format =
      "{{.HostConfig.CpusetCpus}} {{.HostConfig.NanoCpus}} {{.HostConfig.Memory}}";
    const [cpus = "", nanoCpus, bytes] = (
      await docker(["inspect", "--format", format, id])
    ).split(" ");
    found.push(
      describe(service, [
        cpus,
        Number(nanoCpus) / 1e9,
        Number(bytes) / 2 ** 20,
      ]),
    );
  }
  expected.push("write-ahead log in memory");
  const [mount = ""] = (
    await compose([
      ...["exec", "-T", "postgres", "sh", "-c"],
      'grep " $(readlink -f /var/lib/postgresql/data/pg_wal) " /proc/mounts || true',
    ])
  ).split("\n");
  found.push(
    mount.startsWith("tmpfs ") &&
      mount.includes(`size=${String(WRITE_AHEAD_LOG_KIBIBYTES)}k`)
      ? "write-ahead log in memory"
      : `write-ahead log mounted as "${mount}"`,
  );
  return {
    of: `\`${environment}/performance#Limits of the running environment\``,
    measured: found.join("; "),
    met: found.join() === expected.join(),
  };
}

/**
 * How the container of `service` stands: `running`, or why it no longer does,
 * such as that the runtime ended it for taking more than its memory.
 */
export async function standing(service: Service): Promise<string> {
  const [status = "", code, isOutOfMemory] = (
    await docker([
      ...["inspect", "--format"],
      "{{.State.Status}} {{.State.ExitCode}} {{.State.OOMKilled}}",
      await compose(["ps", "--all", "--quiet", service]),
    ])
  ).split(" ");
  return status === "running"
    ? status
    : `${status} with ${String(code)}${isOutOfMemory === "true" ? ", out of memory" : ""}`;
}

/** The CPU seconds that the database of the kernel has used. */
export async function databaseCpuSeconds(): Promise<number> {
  const usage = await compose([
    ...["exec", "-T", "postgres", "cat", "/sys/fs/cgroup/cpu.stat"],
  ]);
  const microseconds = /^usage_usec (\d+)$/m.exec(usage)?.[1];
  return Number(microseconds) / 1_000_000;
}

/**
 * The CPU seconds that the process of `service` has used, and the most
 * memory it has held, in MiB: the 14th and 15th fields of `/proc/1/stat`, in
 * hundredths of a second, and `VmHWM` of `/proc/1/status` (Linux manual,
 * proc_pid_stat(5) and proc_pid_status(5)). A release image has no shell to
 * read them with, so a container of PostgreSQL's image does, in the
 * process namespace of the service.
 */
export async function usage(
  service: Service,
): Promise<{ readonly cpuSeconds: number; readonly mebibytes: number }> {
  const files = await docker([
    ...["run", "--rm", "--entrypoint=cat"],
    `--pid=container:${await compose(["ps", "--quiet", service])}`,
    await docker([
      ...["inspect", "--format", "{{.Image}}"],
      await compose(["ps", "--quiet", "postgres"]),
    ]),
    ...["/proc/1/stat", "/proc/1/status"],
  ]);
  // Counted from after the process's name, in parentheses, the second field.
  const fields = files.slice(files.indexOf(") ") + 2).split(" ");
  return {
    cpuSeconds: (Number(fields[11]) + Number(fields[12])) / 100,
    mebibytes: Number(/^VmHWM:\s+(\d+) kB$/m.exec(files)?.[1]) / 1024,
  };
}
