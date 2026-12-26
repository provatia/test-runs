/**
 * Client of the Provatia assessment platform's HTTP API: a request
 * function, and the types of its requests and responses, which the build
 * writes from the API's OpenAPI description, each under its schema's name.
 *
 * @packageDocumentation
 */
export type * from "./openapi.js";
export {
  type Answer,
  request,
  requestFile,
  type RequestOptions,
} from "./request.js";
export { whenShownAfter } from "./shown.js";
