import { spawnSync } from "node:child_process";

import { expect, test } from "vitest";

import { ROOT } from "../lib/workspace.ts";

test.each([
  "conformance/validate-documents.sh",
  "packages/player/scripts/serve-page.ts",
  "scripts/bundles/compress.ts",
  "scripts/generate-api-types.ts",
  "scripts/lib/authenticator-code.ts",
  "scripts/test-gallery.sh",
  "scripts/test-gallery.sh packages/player-components --config",
])("a script that lacks an argument prints its usage: %s", (line) => {
  const command = line.split(" ");
  const { status, stderr } = spawnSync(
    line.includes(".ts") ? process.execPath : "bash",
    command,
    { cwd: ROOT, encoding: "utf8" },
  );
  expect(stderr).toMatch(/^usage: .+\n$/i);
  expect(status).toBe(2);
});
