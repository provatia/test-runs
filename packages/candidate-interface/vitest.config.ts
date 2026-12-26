import { defineConfig } from "vitest/config";

// The unit tests of the candidate interface, in Node.js. What its pages show is
// tested in a browser, in `test/pictures/` and `test/pages/`.
export default defineConfig({
  test: { include: ["test/unit/**/*.test.ts"] },
});
