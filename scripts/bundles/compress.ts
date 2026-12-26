/**
 * Writes beside each script and stylesheet of a bundle its compressed
 * copies, `<file>.br` and `<file>.gz`, which a service of `crates/` sends
 * in the file's place to a browser that accepts them, so that it compresses
 * nothing itself.
 *
 * Usage: `node scripts/bundles/compress.ts <directory>`, after the build of
 * the bundle in `directory`, relative to the working directory.
 */
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { brotliCompressSync, gzipSync } from "node:zlib";

const [directory] = process.argv.slice(2);
if (directory === undefined) {
  console.error("Usage: node scripts/bundles/compress.ts <directory>");
  process.exit(2);
}

for (const name of readdirSync(directory, {
  recursive: true,
  encoding: "utf8",
})) {
  if (/\.(?:css|js)$/.test(name)) {
    const path = join(directory, name);
    const content = readFileSync(path);
    // Brotli's default is its highest quality; gzip's is not.
    writeFileSync(`${path}.br`, brotliCompressSync(content));
    writeFileSync(`${path}.gz`, gzipSync(content, { level: 9 }));
  }
}
