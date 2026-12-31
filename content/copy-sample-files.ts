/**
 * Copies the pictures, the sound, and the modules of the sample content
 * package from the rendering fixtures of `conformance/fixtures/rendering/`. A
 * file the sample's manifest names under `items/` lies at the path of its
 * fixture's file below `items/`, and a module under `modules/` is one of the
 * fixture `portable-custom/response`, whose item resolves its modules from the
 * package's root. The items are the sample's own: they hold keys and points,
 * which their fixtures do without. Every run copies the same bytes, which
 * `test/copy-sample-files.test.ts` compares with the committed files.
 *
 * Usage: `pnpm copy-sample-files`
 */
import { copyFileSync, mkdirSync, readFileSync } from "node:fs";

/** The root of the sample package. */
const SAMPLE = new URL("sample/", import.meta.url);

/** The directory of the rendering fixtures. */
const FIXTURES = new URL("../conformance/fixtures/rendering/", import.meta.url);

/** The modules of the fixture whose item the sample's last item is. */
const MODULES_FIXTURE = "portable-custom/response/modules/";

/** A file of the sample package, and the fixture's file it is copied from. */
interface SampleCopy {
  /** Its path in the sample package. */
  readonly copy: string;
  /** Its path under `conformance/fixtures/rendering/`. */
  readonly fixture: string;
}

/** Each file the sample's manifest names that is copied from a fixture. */
export function sampleCopies(): SampleCopy[] {
  const manifest = readFileSync(new URL("imsmanifest.xml", SAMPLE), "utf8");
  return [...manifest.matchAll(/<file href="([^"]+)"\/>/g)].flatMap(
    ([, copy = ""]) => {
      if (copy.startsWith("items/") && !copy.endsWith("/item.xml")) {
        return [{ copy, fixture: copy.slice("items/".length) }];
      }
      if (copy.startsWith("modules/")) {
        return [
          { copy, fixture: MODULES_FIXTURE + copy.slice("modules/".length) },
        ];
      }
      return [];
    },
  );
}

if (import.meta.main) {
  for (const { copy, fixture } of sampleCopies()) {
    const target = new URL(copy, SAMPLE);
    mkdirSync(new URL(".", target), { recursive: true });
    copyFileSync(new URL(fixture, FIXTURES), target);
  }
}
