# @provatia/platform-client

The TypeScript client of the assessment platform's HTTP API, which the staff interface and the candidate interface use for every request they make to it. It holds the request function both make it with, the types of the API's requests and responses, generated from the published description, and the timer by which a page asks again while it is shown.

## Use

```ts
import type { Me, ProblemCode } from "@provatia/platform-client";

function greeting(me: Me): string {
  return `${me.display_name} (${me.roles.join(", ")})`;
}

const refused: ProblemCode = "sign_in_failed";
console.log(greeting, refused);
```

## Exports

| Export | Holds |
|---|---|
| `request` | The answer to a request on the page's origin, as an `Answer`: the JSON value, or the status and problem document of a refusal, with status 0 when no answer came within the time the request states, or else 2 minutes, or 12 for a file, the request was aborted, or the body is not JSON; it never rejects |
| `requestFile` | The answer to a request answered with a file, such as an exported package, as a `Blob`, or the refusal |
| `Answer`, `RequestOptions` | The answer a request gives, and the body, media type, file, bearer token, idempotency key, abort signal, and longest time it takes |
| `whenShownAfter` | Calls a function once a time has passed while the page is shown, and at once when a page hidden meanwhile is shown again or the device of a shown one comes online, so that a hidden page asks for nothing on a timer |
| `paths`, `operations`, `components` | The types openapi-typescript generates from `docs/platform-api/openapi.json` |
| `Me`, `Examination`, `ObservedEntry`, `ProblemCode`, and the others of `src/index.ts` | The requests and answers of the API by the names of its description, each with what it holds |

## How it works

```mermaid
flowchart LR
  handlers["provatia-platform's handlers"] -- "provatia-platform openapi" --> description["docs/platform-api/openapi.json"]
  description -- "generate-types" --> generated["src/openapi.ts"]
  generated --> index["src/index.ts<br/>the schemas by name"]
```

The description is generated from the handlers that serve the API, and the types from the description, so a type names exactly what an endpoint takes or returns. A test of `provatia-platform` fails when the committed description differs from the handlers', and one of this package when the committed types differ from the description's.

## Tests

| Command | Runs |
|---|---|
| `pnpm --filter @provatia/platform-client test` | That `src/openapi.ts` is what `generate-types` writes from the committed description, what a request gives when it is answered, refused, or left unanswered, and when a page that was hidden, or without a connection, asks again |
