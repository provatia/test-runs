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
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";

import {
  type Finding,
  placeOf,
  report,
  type RepositoryFile,
  repositoryFiles,
  ROOT,
} from "./workspace.ts";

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

/**
 * The steps of a page. An output block follows its shell block with nothing
 * but blank lines between them.
 */
export function stepsOf(page: RepositoryFile): Step[] {
  return Array.from(
    page.text.matchAll(
      /^```sh\n([^]*?)^```\n(?:\n*^```(?!sh$)(\w+)\n([^]*?)^```$)?/gm,
    ),
    ({ index, 1: commands = "", 2: language, 3: shown = "" }) => ({
      place: placeOf(page, index),
      commands,
      ...(language === undefined ? {} : { shown: { language, text: shown } }),
    }),
  );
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
  "seconds_left",
  "asset_urls_valid_seconds",
]);

const NUMBER = /^\d+(\.\d+)?$/;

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

function isObject(value: unknown): value is object {
  return typeof value === "object" && value !== null;
}

function matches(shown: unknown, printed: unknown, key = ""): boolean {
  if (ANY_NUMBER.has(key) && NUMBER.test(String(shown))) {
    return NUMBER.test(String(printed));
  }
  if (typeof shown === "string") {
    return typeof printed === "string" && sameText(shown, printed);
  }
  if (!isObject(shown) || !isObject(printed)) {
    return shown === printed;
  }
  const values = new Map(Object.entries(printed));
  const expected = Object.entries(shown);
  return (
    Array.isArray(shown) === Array.isArray(printed) &&
    expected.length === values.size &&
    expected.every(
      ([name, value]) =>
        values.has(name) && matches(value, values.get(name), name),
    )
  );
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
  return Object.fromEntries(
    line.split(",").map((cell, index) => [header[index] ?? index, cell]),
  );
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

/**
 * The pages of the guide in `directory`, in the order of their paths, which
 * puts its README first; the one that takes out what the others made comes
 * after them, and the one that signs out last.
 */
function pagesOf(directory: string): RepositoryFile[] {
  const last = ["data-export.md", "staff.md"];
  const place = ({ path }: RepositoryFile) => last.indexOf(basename(path));
  return repositoryFiles(new RegExp(`^${directory}/.*\\.md$`)).sort(
    (a, b) => place(a) - place(b),
  );
}

/** Timeout of a whole guide's run. */
const GUIDE_TIMEOUT_MILLISECONDS = 600_000;

/**
 * Runs every shell block of the guide in `directory`, page by page, under
 * the repository's root, in one shell with `environment` beside this
 * process's, and the files its pages write as `/tmp/provatia-*` in a
 * directory of the run, so that runs at once keep them apart. Reports each
 * block that prints other than the output its page shows after it, and the
 * one in which a command fails or the run exceeds its bound. The run is
 * spawned, so that a service this process started goes on passing its log
 * records through it.
 */
export async function runGuide(
  directory: string,
  environment: Readonly<Record<string, string>>,
): Promise<void> {
  const steps = pagesOf(directory).flatMap(stepsOf);
  const files = mkdtempSync(join(tmpdir(), "provatia-guide-"));
  try {
    const outputs = join(files, "outputs");
    mkdirSync(outputs);
    const script = join(files, "guide.sh");
    writeFileSync(script, scriptOf(steps, files));
    const guide = spawn("bash", [script], {
      cwd: ROOT,
      stdio: ["ignore", "inherit", "inherit"],
      timeout: GUIDE_TIMEOUT_MILLISECONDS,
      env: { ...process.env, ...environment },
    });
    const [status, signal] = (await once(guide, "close")) as [
      number | null,
      NodeJS.Signals | null,
    ];
    if (status !== 0) {
      // Each block that began has its output.
      const last = steps[readdirSync(outputs).length - 1];
      report([
        {
          place: last?.place ?? directory,
          message:
            signal === null
              ? "a command fails"
              : `still runs ${String(GUIDE_TIMEOUT_MILLISECONDS / 1000)} s after the guide began`,
        },
      ]);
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
