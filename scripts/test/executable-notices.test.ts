import { spawnSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

import { expect, onTestFinished, test } from "vitest";

import { read, ROOT } from "../lib/workspace.ts";

/** The crates below, as cargo unpacks them. */
const REGISTRY = "registry/src/index";

/**
 * The sources of a crate that others wrote in part, as their comments say, so
 * many of them that a computer hardly lists the first of them first.
 */
const TAKEN_FROM_ELSEWHERE = {
  "queue.rs": `// Copyright (c) 2010 A
// Redistribution and use in binary form are permitted.
pub fn push() {}

    /* This software is copyright (C) 1991 B.

    Permission is hereby granted to use it. */
    fn pop() {}

    // Copyright 2020 C, without a word on the use.
`,
  ...Object.fromEntries(
    Array.from({ length: 20 }, (_, place) => [
      `stack-${place}.rs`,
      `// Copyright (c) ${2011 + place} A
// Redistribution and use in binary form are permitted.
`,
    ]),
  ),
};

/** What stands in for each command that the script asks, in shell. */
const COMMANDS = {
  cargo: `cat <<'END'
provatia-a v0.0.0 (/home/someone/provatia-a)|AGPL-3.0-only
tables v1.0.0|Unlicense/MIT
provatia-b v0.0.0 (/home/someone/provatia-b)|Apache-2.0
bare v2.0.0|MIT OR Apache-2.0
tables v1.0.0|Unlicense/MIT
END`,
  rustc: `case "$*" in
"--print sysroot") echo "$CARGO_HOME" ;;
"--print target-libdir") echo "$CARGO_HOME/lib" ;;
--version) echo "rustc 1.100.1 (20ddd0171 2026-11-25)" ;;
esac`,
  apk: `echo "$3 is owned by ca-certificates-bundle-20261020-r0"`,
};

/**
 * What the script writes for `provatia-a` with `args`, whose toolchain links
 * the version `musl` into it, if any.
 */
function notices({ musl, args = [] }: { musl?: string; args?: string[] } = {}) {
  const root = mkdtempSync(join(tmpdir(), "provatia-notices-"));
  onTestFinished(() => {
    rmSync(root, { recursive: true });
  });
  for (const [path, text] of Object.entries({
    "share/doc/rust/COPYRIGHT-library.html": "of the standard library",
    [`${REGISTRY}/tables-1.0.0/LICENSE-MIT`]: "of the crate",
    [`${REGISTRY}/tables-1.0.0/src/unicode/LICENSE-UNICODE`]: "of its tables",
    [`${REGISTRY}/bare-2.0.0/src/lib.rs`]: "",
    ...Object.fromEntries(
      Object.entries(TAKEN_FROM_ELSEWHERE).map(([name, source]) => [
        `${REGISTRY}/tables-1.0.0/src/${name}`,
        source,
      ]),
    ),
    ...(musl === undefined
      ? {}
      : { "lib/self-contained/libc.a": `\0musl\0${musl}\0` }),
    ...Object.fromEntries(
      Object.entries(COMMANDS).map(([name, script]) => [
        `commands/${name}`,
        `#!/bin/sh\n${script}\n`,
      ]),
    ),
  })) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text, { mode: 0o755 });
  }
  const { status, stderr } = spawnSync(
    "sh",
    [
      "scripts/executable-notices.sh",
      "provatia-a",
      join(root, "written"),
      ...args,
    ],
    {
      cwd: ROOT,
      encoding: "utf8",
      env: {
        PATH: `${root}/commands:${process.env["PATH"] ?? ""}`,
        CARGO_HOME: root,
      },
    },
  );
  return {
    status,
    stderr,
    written: (name: string) =>
      readFileSync(join(root, "written", name), "utf8"),
  };
}

/** The parts that the bill in `text` names, with what identifies each. */
function partsOf(text: string) {
  return (JSON.parse(text) as { components: { name: string }[] }).components;
}

test("the notices hold each licence of a crate, wherever in it it lies", () => {
  const { stderr, written } = notices();

  expect(stderr).toBe("");
  const text = written("third-party-notices.txt");
  expect(text).toContain("tables v1.0.0 (Unlicense OR MIT)\n\nof the crate\n");
  expect(text).toContain("tables v1.0.0 (Unlicense OR MIT)\n\nof its tables\n");
  expect(text).toContain(
    `bare v2.0.0 (MIT OR Apache-2.0)\n\n${read("crates/provatia-qti/LICENSE")}`,
  );
  expect(written("LICENSE")).toBe(read("LICENSE"));
  expect(written("rust-standard-library.html")).toBe("of the standard library");
});

test("the notices hold each licence in a comment of a source, once for all its years", () => {
  const text = notices().written("third-party-notices.txt");

  expect(text).toContain(`tables v1.0.0 (Unlicense OR MIT)

// Copyright (c) 2010 A
// Redistribution and use in binary form are permitted.

    /* This software is copyright (C) 1991 B.

    Permission is hereby granted to use it. */
`);
  expect(text).not.toMatch(/2011 A|2020 C|fn p/);
});

test("the bill names each part once, and no path", () => {
  const bill = notices().written("provatia-a.cdx.json");

  expect(JSON.parse(bill)).toMatchObject({
    bomFormat: "CycloneDX",
    specVersion: "1.6",
    metadata: { component: { name: "provatia-a", version: "0.0.0" } },
  });
  expect(partsOf(bill)).toEqual([
    {
      type: "library",
      name: "bare",
      version: "2.0.0",
      purl: "pkg:cargo/bare@2.0.0",
      licenses: [{ expression: "MIT OR Apache-2.0" }],
    },
    // A crate of the workspace is in no registry, so it has no address.
    {
      type: "library",
      name: "provatia-b",
      version: "0.0.0",
      licenses: [{ expression: "Apache-2.0" }],
    },
    {
      type: "library",
      name: "tables",
      version: "1.0.0",
      purl: "pkg:cargo/tables@1.0.0",
      licenses: [{ expression: "Unlicense OR MIT" }],
    },
    {
      type: "library",
      name: "rust-std",
      version: "1.100.1",
      cpe: "cpe:2.3:a:rust-lang:rust:1.100.1:*:*:*:*:*:*:*",
      licenses: [{ expression: "MIT OR Apache-2.0" }],
    },
  ]);
  expect(bill).not.toContain("/home");
});

test("the musl that the toolchain links is named, with its notice", () => {
  const { written } = notices({ musl: "1.2.5" });

  expect(written("third-party-notices.txt")).toContain(
    "musl v1.2.5 (MIT)\n\nmusl as a whole is licensed under the following standard MIT license:\n",
  );
  expect(partsOf(written("provatia-a.cdx.json"))).toContainEqual({
    type: "library",
    name: "musl",
    version: "1.2.5",
    cpe: "cpe:2.3:a:musl-libc:musl:1.2.5:*:*:*:*:*:*:*",
    licenses: [{ expression: "MIT" }],
  });
});

test("a musl whose notice is not kept here is refused by its version", () => {
  const { status, stderr } = notices({ musl: "1.9.0" });

  expect(status).not.toBe(0);
  expect(stderr).toContain("scripts/notices/musl-1.9.0.txt");
});

test("the certificate authorities of an image are named, with their source", () => {
  const { written } = notices({ args: ["/etc/ssl/authorities.crt"] });

  const text = written("third-party-notices.txt");
  expect(text).toContain(
    "ca-certificates-bundle v20261020-r0 (MPL-2.0 AND MIT)\n",
  );
  expect(text).toContain(
    "https://gitlab.alpinelinux.org/alpine/ca-certificates/-/tree/20261020\n",
  );
  expect(partsOf(written("provatia-a.cdx.json"))).toContainEqual({
    type: "library",
    name: "ca-certificates-bundle",
    version: "20261020-r0",
    purl: "pkg:apk/alpine/ca-certificates-bundle@20261020-r0",
    licenses: [{ expression: "MPL-2.0 AND MIT" }],
  });
});
