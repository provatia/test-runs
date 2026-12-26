/**
 * Fails when an example in the documentation of an npm package does not
 * compile: a `ts` or `tsx` code block of its README or of a comment in its
 * sources. Each is checked as a module of the package that imports the
 * package by its name, as a host does, so against its built declarations.
 *
 * Usage: `pnpm check-doc-examples`, after `pnpm build`.
 */
import { join, posix } from "node:path";
import ts from "typescript";

import {
  type Finding,
  report,
  type RepositoryFile,
  repositoryFiles,
  ROOT,
} from "./lib/workspace.ts";

/** An example: its code, and its file and line. */
interface Example {
  readonly language: string;
  readonly code: string;
  readonly path: string;
  readonly line: number;
}

/** The examples of `file`, whose lines may start as a comment's do. */
export function examplesOf({ path, text }: RepositoryFile): Example[] {
  return Array.from(
    text.matchAll(/^( *\* |)```(tsx?)\n([^]*?)^\1```$/gm),
    ({ index, 1: prefix = "", 2: language = "", 3: block = "" }) => ({
      language,
      code: block.replaceAll(
        new RegExp(`^${RegExp.escape(prefix.trimEnd())} ?`, "gm"),
        "",
      ),
      path,
      line: text.slice(0, index).split("\n").length + 1,
    }),
  );
}

/** What the compiler finds wrong in `examples` of the package `directory`. */
export function exampleFindings(
  directory: string,
  examples: readonly Example[],
): Finding[] {
  const configuration = join(ROOT, directory, "tsconfig.json");
  const { options } = ts.parseJsonSourceFileConfigFileContent(
    ts.readJsonConfigFile(configuration, (name) => ts.sys.readFile(name)),
    ts.sys,
    join(ROOT, directory),
    undefined,
    configuration,
  );
  // A module beside the sources finds the package by its own name.
  const modules = new Map(
    examples.map((example, index) => [
      join(
        ROOT,
        directory,
        "src",
        `example-${String(index)}.${example.language}`,
      ),
      example,
    ]),
  );
  const host = ts.createCompilerHost(options);
  host.fileExists = (name) => modules.has(name) || ts.sys.fileExists(name);
  host.readFile = (name) => modules.get(name)?.code ?? ts.sys.readFile(name);
  const program = ts.createProgram(
    [...modules.keys()],
    { ...options, noEmit: true },
    host,
  );
  return [...modules].flatMap(([name, { path, line }]) =>
    ts
      .getPreEmitDiagnostics(program, program.getSourceFile(name))
      .map(({ file, start = 0, messageText }) => {
        const own = file?.getLineAndCharacterOfPosition(start).line ?? 0;
        return {
          place: `${path}:${String(line + own)}`,
          message: ts.flattenDiagnosticMessageText(messageText, " "),
        };
      }),
  );
}

if (import.meta.main) {
  const examples = repositoryFiles(
    /^packages\/[^/]+\/(?:README\.md|src\/.+\.tsx?)$/,
  ).flatMap(examplesOf);
  const packages = Map.groupBy(examples, ({ path }) =>
    posix.join(...path.split("/").slice(0, 2)),
  );
  report(
    [...packages].flatMap(([directory, found]) =>
      exampleFindings(directory, found),
    ),
  );
}
