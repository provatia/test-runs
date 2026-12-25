/**
 * The shell blocks of an API guide and the outputs its pages show after
 * them: their run in one shell, which keeps what each prints, and the
 * comparison of what each printed with what its page shows.
 */
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { type Finding, read, report, ROOT, trackedPaths } from "./workspace.ts";

/** An output block: its language, `json` or another, and its text. */
interface Shown {
  readonly language: string;
  readonly text: string;
}

/** A shell block, and the output block that follows it, if any. */
export interface Step {
  readonly place: string;
  readonly commands: string;
  readonly shown?: Shown;
}

function order(path: string): number {
  return path.endsWith("/README.md") ? 0 : 1;
}

/**
 * The steps of the guide in `directory`: those of its README first, then
 * those of the other pages by name. An output block follows its shell block
 * with nothing but blank lines between them.
 */
export function stepsOf(directory: string): Step[] {
  const pages = trackedPaths()
    .filter((path) => path.startsWith(`${directory}/`) && path.endsWith(".md"))
    .sort((a, b) => order(a) - order(b) || a.localeCompare(b));
  return pages.flatMap((path) => {
    const text = read(path);
    return Array.from(
      text.matchAll(/^```sh\n([^]*?)^```\n(?:\n*^```(\w+)\n([^]*?)^```$)?/gm),
      ({ index, 1: commands = "", 2: language, 3: shown = "" }) => ({
        place: `${path}:${String(text.slice(0, index).split("\n").length)}`,
        commands,
        ...(language === undefined || language === "sh"
          ? {}
          : { shown: { language, text: shown } }),
      }),
    );
  });
}

/**
 * One script that runs `steps` in one shell, stopping at the first command
 * that fails, and writes what the step `i` prints to `<files>/outputs/<i>`.
 * What the commands name `/tmp/provatia-*` is in `files`.
 */
export function scriptOf(steps: readonly Step[], files: string): string {
  return [
    "set -euo pipefail",
    ...steps.map(({ commands }, index) => {
      const own = commands.replaceAll("/tmp/provatia-", `${files}/`);
      return `{\n${own}} >${join(files, "outputs", String(index))}`;
    }),
  ].join("\n");
}

/** The members whose number a run draws or measures anew. */
const ANY_NUMBER = new Set([
  "entry_number",
  "duration",
  "seconds",
  "asset_urls_valid_seconds",
]);

/** What a run makes anew, and the word that stands for it. */
const MADE_ANEW: readonly (readonly [RegExp, string])[] = [
  [/\b[a-z]{3}_[0-9a-z]{26}\b/g, "<identifier>"],
  [/^[0-9a-z]{26}$/, "<position>"],
  [/^[0-9a-f]{32}$/, "<pseudonym>"],
  [/\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:\d{2})/g, "<time>"],
  [/^([0-9A-Z]{6}|[0-9A-Z]{12}|[0-9A-Z]{16})$/, "<code>"],
  [/^http:\/\/127\.0\.0\.1:\d+\//, "<address>/"],
];

function general(text: string): string {
  return MADE_ANEW.reduce(
    (result, [pattern, word]) => result.replace(pattern, word),
    text,
  );
}

/**
 * Whether `printed` is the text `shown`, where `...` stands for any text,
 * as a page shortens a long value such as an item's markup.
 */
function sameText(shown: string, printed: string): boolean {
  const pattern = general(shown)
    .split("...")
    .map((part) => RegExp.escape(part))
    .join("[^]*");
  return new RegExp(`^${pattern}$`).test(general(printed));
}

function matches(shown: unknown, printed: unknown, key = ""): boolean {
  if (ANY_NUMBER.has(key) && !Number.isNaN(Number(shown))) {
    return printed !== "" && !Number.isNaN(Number(printed));
  }
  if (typeof shown === "string") {
    return typeof printed === "string" && sameText(shown, printed);
  }
  if (Array.isArray(shown)) {
    return (
      Array.isArray(printed) &&
      shown.length === printed.length &&
      shown.every((value, index) => matches(value, printed[index]))
    );
  }
  if (typeof shown === "object" && shown !== null) {
    if (typeof printed !== "object" || printed === null) {
      return false;
    }
    const names = Object.keys(shown);
    return (
      names.length === Object.keys(printed).length &&
      names.every(
        (name) =>
          name in printed &&
          matches(
            (shown as Record<string, unknown>)[name],
            (printed as Record<string, unknown>)[name],
            name,
          ),
      )
    );
  }
  return shown === printed;
}

/** The JSON values of `text`, one after another, in an array. */
function valuesOf(text: string): unknown {
  try {
    return JSON.parse(
      execFileSync("jq", ["--slurp", "--compact-output", "."], {
        input: text,
        encoding: "utf8",
        stdio: ["pipe", "pipe", "ignore"],
      }),
    );
  } catch {
    return undefined;
  }
}

/** The cells of a CSV line without quoted commas, by the header's names. */
function cellsOf(header: readonly string[], line: string): unknown {
  const cells = line.split(",");
  return cells.length === header.length
    ? Object.fromEntries(cells.map((cell, index) => [header[index], cell]))
    : line;
}

function outputsMatch({ language, text }: Shown, printed: string): boolean {
  if (language === "json") {
    const expected = valuesOf(text);
    return expected !== undefined && matches(expected, valuesOf(printed));
  }
  // CSV ends its lines with CRLF (RFC 4180), which a page shows as LF.
  const expected = text.trimEnd().split("\n");
  const actual = printed.trimEnd().split(/\r?\n/);
  if (language === "csv") {
    const header = (expected[0] ?? "").split(",");
    return matches(
      expected.map((line) => cellsOf(header, line)),
      actual.map((line) => cellsOf(header, line)),
    );
  }
  return matches(expected, actual);
}

/**
 * What differs between what `step` printed and what its page shows: a step
 * without an output block prints nothing. JSON is compared as values, CSV
 * by cell, and other text by line; `...` in a shown text stands for any
 * text. What every run makes anew stands for
 * any value of its kind: identifiers, times, codes, the kernel's address,
 * and the numbers of `ANY_NUMBER`.
 */
export function differenceOf(step: Step, printed: string): Finding[] {
  const { place, shown } = step;
  if (shown === undefined) {
    return printed === ""
      ? []
      : [{ place, message: `prints what its page does not show:\n${printed}` }];
  }
  return outputsMatch(shown, printed)
    ? []
    : [
        {
          place,
          message: `prints\n${printed}\nwhere its page shows\n${shown.text}`,
        },
      ];
}

/** The bound of a whole guide's run. */
const GUIDE_MILLISECONDS = 600_000;

/**
 * Runs every shell block of the guide in `directory`, under the
 * repository's root, in one shell with `environment` beside this
 * process's, and the files its pages write as `/tmp/provatia-*` in a
 * directory of the run, so that runs at once keep them apart. Reports each
 * block that prints other than the output its page shows after it, and
 * fails when a command fails or the run exceeds its bound. The run is
 * spawned, so that a service this process started goes on passing its log
 * records through it.
 */
export async function runGuide(
  directory: string,
  environment: Readonly<Record<string, string>>,
): Promise<void> {
  const steps = stepsOf(directory);
  const files = mkdtempSync(join(tmpdir(), "provatia-guide-"));
  try {
    const outputs = join(files, "outputs");
    mkdirSync(outputs);
    const script = join(files, "guide.sh");
    writeFileSync(script, scriptOf(steps, files));
    const guide = spawn("bash", [script], {
      cwd: ROOT,
      stdio: ["ignore", "inherit", "inherit"],
      timeout: GUIDE_MILLISECONDS,
      env: { ...process.env, ...environment },
    });
    const [status, signal] = (await once(guide, "close")) as [
      number | null,
      NodeJS.Signals | null,
    ];
    if (status !== 0) {
      process.exitCode = 1;
      console.error(
        signal === null
          ? `a command of the guide ${directory} failed`
          : `the guide ${directory} did not run within ${String(GUIDE_MILLISECONDS / 1000)} s`,
      );
      return;
    }
    report(
      steps.flatMap((step, index) =>
        differenceOf(step, readFileSync(join(outputs, String(index)), "utf8")),
      ),
    );
  } finally {
    rmSync(files, { recursive: true, force: true });
  }
}
