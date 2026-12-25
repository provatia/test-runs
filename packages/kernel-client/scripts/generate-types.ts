/**
 * Generates `src/openapi.ts`, the TypeScript types of the kernel API, from
 * the committed OpenAPI description, `docs/kernel-api/openapi.json`. A test fails
 * when the committed types differ from what this generates.
 *
 * Usage: `pnpm --filter @provatia/kernel-client generate-types`
 */
import { writeFile } from "node:fs/promises";
import openapiTS, { astToString } from "openapi-typescript";

/** The committed description the types are generated from. */
const OPENAPI_DESCRIPTION = new URL(
  "../../../docs/kernel-api/openapi.json",
  import.meta.url,
);

/** The file that holds the generated types. */
export const TYPES_FILE = new URL("../src/openapi.ts", import.meta.url);

/** The first line of the generated file. */
const HEADER = `// Generated from docs/kernel-api/openapi.json by scripts/generate-types.ts. Do not edit.\n\n`;

/** The types of the kernel API, as `src/openapi.ts` holds them. */
export async function generateTypes(): Promise<string> {
  // JSON Schema reads an object schema without properties as any object;
  // openapi-typescript reads it as an empty one unless told otherwise.
  // `immutable` makes every generated member `readonly`, as the overrides
  // of `src/types.ts` are.
  const ast = await openapiTS(OPENAPI_DESCRIPTION, {
    emptyObjectsUnknown: true,
    immutable: true,
  });
  return HEADER + astToString(ast);
}

if (import.meta.main) {
  await writeFile(TYPES_FILE, await generateTypes());
}
