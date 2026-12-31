# @provatia/attempt-controller

`AttemptController` runs an attempt through the kernel's candidate endpoints with no DOM, for an interface built with any technology; `@provatia/player-components` and `@provatia/player` are built on it.

## Use

```ts
import { AttemptController, type ResponseId } from "@provatia/attempt-controller";

const controller = await AttemptController.open({
  baseUrl: "https://kernel.example",
  candidateSessionToken: "ten_06hzp1s2bq4m9c7xk3d5r8tvwa_<64 hexadecimal digits>",
});
controller.subscribe((snapshot) => {
  console.log(snapshot.state, snapshot.item?.item, snapshot.saves, snapshot.timers);
});
const shown = controller.snapshot.item;
if (shown !== undefined) {
  controller.respond(shown.item, "RESPONSE" as ResponseId, { base: { identifier: "ChoiceB" } });
}
await controller.navigate({ move: "next" });
await controller.end();
controller.close();
```

## Exports

`AttemptController` and the `Snapshot` it exposes; an error class for each reason an operation rejects; `SaveStore`, which a host without IndexedDB gives, as `memoryStore`, and `forgetHeldResponses`, which removes every response the device holds, as a host does once the attempt continues in another browser; `fileValue`, which gives a file as a response; and the `Highlight` the candidate makes, with its bounds `MAX_HIGHLIGHTS` and `MAX_NOTE_LENGTH`, the `Highlighting` that changes them, and `forgetHighlights`. [`src/index.ts`](src/index.ts) names them all, with the types of `@provatia/kernel-client` they use.

## How it works

```mermaid
sequenceDiagram
  participant UI as interface
  participant C as AttemptController
  participant S as SaveStore
  participant K as kernel
  UI->>C: respond(item, response, value)
  C-->>UI: snapshot, save accepted
  C->>S: put(save)
  C-->>UI: snapshot, save held
  C->>K: save, repeated under one save identifier
  K-->>C: acknowledgement
  C->>S: update(without the save and those before it)
  C-->>UI: snapshot, save saved
```

The states an attempt goes through, each adopted from what the kernel reports, are drawn at `AttemptController` in `controller.ts`, and for a candidate in the [player guide](../../docs/player.md#the-states-of-the-attempt).

| Module | Holds |
|---|---|
| `controller.ts` | The operations, and the states an attempt goes through |
| `snapshot.ts` | What an interface reads, and what each member means |
| `item-on-screen.ts` | What a snapshot shows of an item just retrieved |
| `save-queue.ts` | The versions of each answer, from the moment one is given until the kernel acknowledges or refuses it, or takes a later one |
| `save-store.ts` | Where they are held on the device: IndexedDB, with the local storage for one that it has not taken yet; memory; or a `SaveStore` of the host's |
| `same-response.ts` | Whether a response given here is the one that the kernel has recorded |
| `highlights.ts`, `highlight-holding.ts` | A highlight and its note; where they are held on the device, and the operations on them, which load at the first call of `highlights()` |
| `repeated-requests.ts` | Which failures are sent again, and after which pause |
| `countdown.ts` | The times the kernel reports, between its answers |

What an interface built on it allows for:

- **A failure is not always the candidate's to act on.** A request that the kernel does not answer, fails at, or refuses with `tenant_suspended` is sent again, the opening, a move, and the end included. One without an answer, or with the page of a captive portal in its place, shows as `isConnected` false, one answered with 429 or 503 as `isUnavailable` while it waits for its `Retry-After` and its pause, one refused because the operator has suspended the tenant as `isTenantSuspended`, and any other only as the save still held. `reconnect()` sends again at once what waits for its pause, or, but for a file, for its answer, and asks where the attempt stands, as when the browser says that the device is online or the page is shown again. `failure` holds what will not mend itself: a refused candidate session token, a store that fails, or a proxy that refuses an upload.
- **A save a proxy refuses stays held and unsent** until the attempt is next opened, so that the saves after it go on. Until the candidate gives that response again, leaving its item rejects with an `UnsentResponseError`.
- **Only the page may hold a response.** `hasUnstored` says that the device's store did not take one that the kernel has not saved, and `unsentItems` names the items with one that a proxy refused: an interface says then that it is not saved. `hasRefused` says that the kernel lacks one, and `refusedItems` names the items among these that still take it. A response that a full device did not take, given without a connection after one that it did, is saved over that one also where another page has changed away from it and back since: the kernel says that it took the earlier one, not that it was chosen anew.
- **A response names its item**, since an interaction may report after the candidate has left it. The kernel decides whether the item still takes it, and a refusal is in `refusals`.
- **An answer that waited replaces none given elsewhere since.** One held for more than 10 seconds, or since an earlier page, is compared with what the kernel has recorded before it is sent. Where another device or page has answered since, it is dropped, and stands in `refusals` without a `problem`. The kernel tells no time of a response, so that an answer changed elsewhere and changed back looks as though it had stayed.
- **A play and a comment are not held on the device.** A comment given during a break waits in the page until the candidate returns. They are lost with the page when it closes before the kernel has acknowledged them.
- **Highlights and notes never leave the device.** `highlights()` gives their operations once their code has loaded, which it does at its first call, and the snapshot shows those held soon after; the player calls it once the first item is shown, so that their code is no part of the first load; `highlight`, `writeNote`, and `removeHighlight` hold them in the IndexedDB database `provatia-highlights`, or in memory without IndexedDB, and send no request. A device holds those of one attempt: opening an attempt removes any other's, the end of the attempt removes them, and `forgetHighlights()` removes all, as a host does once the attempt continues in another browser. Two pages of one attempt each hold what they make, and show the other's once opened again.
- **A break starts once the kernel says so.** `breaks` is there only for a candidate who is granted breaks. `takeBreak()` sends its request after the responses given before, and the time runs, with `breaks.state` at `asked_for`, until the kernel has answered, which without a connection is once there is one; `takeBreakBack()` gives it up: one that the kernel had started all the same ends without the snapshot ever showing it. On a break the snapshot holds no item, response, comment, or highlight, `returnFromBreak()` ends it, and the kernel does so at the limit of breaks, or a client: the item is then back by itself, and an interface that keeps it hidden until the candidate asks for it does so on its own. A client that suspends the attempt ends the break, after which `returnFromBreak()` does nothing.
- **A renewal has time to fail.** The item is retrieved again after half the validity of its asset URLs. With the kernel's shortest, 10 minutes, at least 270 seconds then remain: six retrievals that each time out, and the pauses between them.

## Tests

| Command | Runs |
|---|---|
| `pnpm --filter @provatia/attempt-controller test` | Tests against a stand-in, `test/scripted-kernel.ts`, in Node.js and in Chromium |
| `pnpm --filter @provatia/attempt-controller test-kernel` | Tests against a kernel ([Testing](../../docs/testing.md#suites-against-a-kernel)) |
