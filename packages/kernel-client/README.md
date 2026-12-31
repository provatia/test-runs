# @provatia/kernel-client

The TypeScript client of the kernel's [candidate endpoints](../../docs/kernel-api/candidate.md), for the attempt a candidate session token is for. `@provatia/attempt-controller` uses it, as can any interface that talks to the kernel directly.

## Use

```ts
import { CandidateClient } from "@provatia/kernel-client";

const client = await CandidateClient.connect({
  baseUrl: "https://kernel.example",
  candidateSessionToken: "ten_06hzp1s2bq4m9c7xk3d5r8tvwa_<64 hexadecimal digits>",
});
const view = await client.item();
console.log(view.item, view.markup);
```

## Exports

`CandidateClient` has a method for each candidate endpoint. Its requests reject with a `ProblemError` for a refusal or a failure of the kernel, and with an `UnexpectedResponseError` for an answer of an intermediary's. [`src/index.ts`](src/index.ts) names the rest: the limits the kernel sets, the schemas of the API, an identifier type for each kind of thing, and `numberOf`, the number a single `float` or `integer` of the JSON binding of QTI values holds, which the interfaces of the assessment platform read in its values too.

## How it works

```mermaid
flowchart LR
  description["docs/kernel-api/openapi.json"] -- "scripts/generate-api-types.ts" --> generated["src/openapi.ts"]
  generated --> types["src/types.ts<br/>identifiers of their own"]
  types --> client["CandidateClient"]
  client -- "candidate endpoints" --> kernel[("kernel")]
```

The build writes the types from the description of the API, and they are not committed, so a change of a schema that the client does not follow fails its type check. The query of an upload is no schema: `src/types.ts` states its members, and the kernel suite of `@provatia/attempt-controller` that no request has another. Every member is `readonly`, and an object schema without properties holds any object, as JSON Schema reads it.

## Tests

| Command | Runs |
|---|---|
| `pnpm --filter @provatia/kernel-client test` | Unit tests |
| `pnpm --filter @provatia/kernel-client test-kernel` | Tests against a kernel ([Testing](../../docs/testing.md#suites-against-a-kernel)) |
