import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../src/locales/examinations/english.ts";

import KERNEL from "../../../../../docs/kernel-api/openapi.json" with { type: "json" };
import PLATFORM from "../../../../../docs/platform-api/openapi.json" with { type: "json" };

test("everything that can happen to an entry has a name, and nothing else", () => {
  // The platform's kinds are those its description names with a full stop.
  const ofPlatform =
    PLATFORM.components.schemas.Happening.properties.type.description.match(
      /(?<=`)[a-z_]+\.[a-z_]+(?=`)/g,
    );
  expect(Object.keys(EXAMINATIONS.incidents.types).sort()).toEqual(
    [...(ofPlatform ?? []), ...KERNEL.components.schemas.TrailKind.enum].sort(),
  );
});
