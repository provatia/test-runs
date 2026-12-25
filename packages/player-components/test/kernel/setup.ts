import { OPERATIONS } from "@provatia/kernel-testing/management";
import { kernelTestSetup } from "@provatia/kernel-testing/setup";

export default kernelTestSetup([
  "item",
  "standalone",
  { name: "files", testPackage: OPERATIONS, reviewPolicy: "responses" },
  { name: "redrawing", testPackage: OPERATIONS },
  { name: "feedback", testPackage: OPERATIONS },
  { name: "printed", testPackage: OPERATIONS },
]);
