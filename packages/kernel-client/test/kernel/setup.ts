import { OPERATIONS } from "@provatia/kernel-testing/management";
import { kernelTestSetup } from "@provatia/kernel-testing/setup";

export default kernelTestSetup([
  "assets",
  "connecting",
  "item",
  "saving",
  "stale-revision",
  "moving",
  "submitting",
  "ending",
  "waiting",
  "aborting",
  { name: "uploading", testPackage: OPERATIONS },
  { name: "playing", testPackage: OPERATIONS },
  { name: "commenting", testPackage: OPERATIONS },
  {
    name: "reviewing",
    testPackage: OPERATIONS,
    reviewPolicy: "responses_and_solutions",
  },
]);
