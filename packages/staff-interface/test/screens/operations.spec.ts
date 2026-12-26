import { expect } from "@playwright/test";

import {
  operations,
  SCREENS_OF_OPERATIONS,
  WITHOUT_A_SCREEN,
} from "./operations.ts";
import { test } from "./support.ts";

/** platform/staff-interface/navigation#Operation new in the API */
test("every operation a staff session may perform has a screen that offers it, or a reason why none does", () => {
  const placed = [
    ...Object.keys(SCREENS_OF_OPERATIONS),
    ...Object.keys(WITHOUT_A_SCREEN),
  ];
  expect([...placed].sort()).toEqual(
    operations()
      .filter(({ isOfStaffSession }) => isOfStaffSession)
      .map(({ id }) => id)
      .sort(),
  );
});
