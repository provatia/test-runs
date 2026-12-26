import type { ReactNode } from "react";
import { expect, onTestFinished, test, vi } from "vitest";

import {
  type Changing,
  useChanging,
  useLoaded,
} from "../../../src/api/loading.ts";
import {
  type Operation,
  type Read,
  useOperation,
} from "../../../src/api/operation.ts";
import { RefusalNotice } from "../../../src/api/refusal.tsx";
import { ENGLISH } from "../../../src/locales/english.ts";
import { drawn, showScreen } from "../../support.tsx";

/** An operation on a screen, whose requests the test answers one by one. */
function operationOf(options?: Parameters<typeof useOperation>[0]) {
  const held: { operation?: Operation } = {};
  function Holder(): ReactNode {
    held.operation = useOperation(options);
    return null;
  }
  showScreen(<Holder />);
  const sent: {
    body: unknown;
    key: string | null;
    tag: string | null;
    answer: () => void;
  }[] = [];
  const statuses: number[] = [];
  const fetching = vi
    .spyOn(window, "fetch")
    .mockImplementation(async (input, init) => {
      const request = new Request(
        input instanceof Request ? input : new URL(input, window.location.href),
        init,
      );
      const text = await request.text();
      const body: unknown = text === "" ? undefined : JSON.parse(text);
      await new Promise<void>((resolve) => {
        sent.push({
          body,
          key: request.headers.get("idempotency-key"),
          tag: request.headers.get("if-match"),
          answer: resolve,
        });
      });
      const status = statuses.shift() ?? 200;
      return Response.json(
        { type: "about:blank", title: "", status, code: "internal_error" },
        { status },
      );
    });
  onTestFinished(() => fetching.mockRestore());
  return {
    sent,
    press: (row: string) =>
      held.operation?.send("POST", "/v1/rows", { body: { row } }),
    act: (act: string) =>
      held.operation?.send("POST", `/v1/${act}`, {
        body: { room: "Lab 2" },
        isAnew: true,
      }),
    change: (tag: string, renew: () => Promise<void>) =>
      held.operation?.send("PATCH", "/v1/me", {
        body: { locale: "id" },
        changes: { tag, renew },
      }),
    upload: (content: Blob) =>
      held.operation?.send("POST", "/v1/packages", {
        file: { content, mediaType: "application/zip" },
      }),
    refuseNext: (status = 500) => {
      statuses.push(status);
    },
    refusal: () => held.operation?.refusal,
    isPending: () => held.operation?.isPending,
  };
}

test("a form is known to be sent until it is answered, and a second press is left out meanwhile", async () => {
  const { sent, press, isPending } = operationOf();
  const first = press("Ani");
  expect(await press("Budi")).toBeUndefined();
  await expect.poll(() => sent.length).toBe(1);
  expect(isPending()).toBe(true);
  sent[0]?.answer();
  expect(await first).toBeDefined();
  await expect.poll(isPending).toBe(false);
  expect(sent.map(({ body }) => body)).toEqual([{ row: "Ani" }]);
});

test("each row pressed is sent in its turn and once, and a refusal of one stays though the next is carried out", async () => {
  const { sent, press, refuseNext, refusal } = operationOf({ isOfRows: true });
  refuseNext();
  const pressed = [press("Ani"), press("Budi")];
  expect(await press("Budi")).toBeUndefined();
  await expect.poll(() => sent.length).toBe(1);
  sent[0]?.answer();
  await expect.poll(() => sent.length).toBe(2);
  sent[1]?.answer();
  expect(await pressed[0]).toBeUndefined();
  expect(await pressed[1]).toBeDefined();
  expect(sent.map(({ body }) => body)).toEqual([
    { row: "Ani" },
    { row: "Budi" },
  ]);
  await drawn();
  expect(refusal()?.status).toBe(500);

  // What is pressed next starts anew, and does once what the refused press
  // may have done.
  const again = press("Ani");
  await expect.poll(() => sent.length).toBe(3);
  sent[2]?.answer();
  await again;
  await drawn();
  expect(refusal()).toBeUndefined();
  expect(sent[2]?.key).toBe(sent[0]?.key);

  // Once it is known to be done, the same press asks for another.
  const another = press("Ani");
  await expect.poll(() => sent.length).toBe(4);
  sent[3]?.answer();
  await another;
  expect(sent[3]?.key).not.toBe(sent[0]?.key);
});

test("what others take back too, as a pause, is another request at each press, and what adds up, as time, is repeated", async () => {
  const { sent, act, press, refuseNext } = operationOf();
  const keyOf = async (pressed: Promise<unknown> | undefined) => {
    const count = sent.length;
    await expect.poll(() => sent.length).toBe(count + 1);
    sent[count]?.answer();
    await pressed;
    return sent[count]?.key;
  };
  refuseNext();
  refuseNext();
  const first = await keyOf(act("pause"));
  const added = await keyOf(press("5 minutes"));

  // Both were carried out, though their answers were failures, and a
  // colleague has let the candidates go on.
  expect(await keyOf(act("pause"))).not.toBe(first);
  expect(await keyOf(press("5 minutes"))).toBe(added);
});

/** platform/staff-interface/actions#Role taken away meanwhile */
test("a change is sent on the tag it was read with, and read again once refused for another's", async () => {
  const { sent, change, refuseNext, refusal } = operationOf();
  const renew = vi.fn(() => Promise.resolve());
  refuseNext(412);
  const changed = change('"read"', renew);
  await expect.poll(() => sent.length).toBe(1);
  sent[0]?.answer();
  expect(await changed).toBeUndefined();
  expect(sent[0]?.tag).toBe('"read"');
  expect(renew).toHaveBeenCalledOnce();
  await drawn();
  expect(refusal()?.status).toBe(412);
});

test("a file the browser can no longer read, as one corrected since it was chosen, is refused as that and not sent", async () => {
  const { sent, upload, refusal } = operationOf();
  const reading = vi
    .spyOn(Blob.prototype, "arrayBuffer")
    .mockRejectedValue(new DOMException("changed", "NotReadableError"));
  onTestFinished(() => reading.mockRestore());
  expect(await upload(new Blob(["changed"]))).toBeUndefined();
  await drawn();
  expect(sent).toEqual([]);
  const { host } = showScreen(<RefusalNotice refusal={refusal()} />);
  expect(host.textContent).toBe(ENGLISH.fileChanged);
});

test("a change refused since a colleague's came first is told of once theirs is read, so that the next is made on it", async () => {
  const tags: (string | null)[] = [];
  let read: () => void = () => undefined;
  let reads = 0;
  const fetching = vi
    .spyOn(window, "fetch")
    .mockImplementation(async (input, init) => {
      const request = new Request(
        input instanceof Request ? input : new URL(input, window.location.href),
        init,
      );
      if (request.method === "PATCH") {
        tags.push(request.headers.get("if-match"));
        return tags.length === 1
          ? Response.json(
              { status: 412, code: "precondition_failed" },
              { status: 412 },
            )
          : Response.json({});
      }
      reads += 1;
      if (reads === 2) {
        await new Promise<void>((resolve) => {
          read = resolve;
        });
      }
      return Response.json({}, { headers: { etag: `"${String(reads)}"` } });
    });
  onTestFinished(() => fetching.mockRestore());
  const held: { operation?: Operation; change?: () => Promise<unknown> } = {};
  function Holder(): ReactNode {
    const operation = useOperation();
    const { read: changes } = useChanging(useLoaded<object>("/v1/me"));
    held.operation = operation;
    held.change = () =>
      operation.send("PATCH", "/v1/me", { body: {}, changes });
    return changes.tag;
  }
  const { host } = showScreen(<Holder />);
  await expect.poll(() => host.textContent).toBe('"1"');

  void held.change?.();
  await expect.poll(() => reads).toBe(2);
  await drawn();
  expect(held.operation?.refusal).toBeUndefined();
  read();
  await expect.poll(() => held.operation?.refusal?.status).toBe(412);
  await held.change?.();
  expect(tags).toEqual(['"1"', '"2"']);
});

/**
 * The form of a topic, on a platform that keeps it: `save` gives what the
 * press answers, and with `fate` the request is lost before it was carried out
 * or after, or the proxy gives up waiting for its answer.
 */
async function topicForm() {
  const path = `/v1/content/itm_${crypto.randomUUID()}`;
  const kept = { topic: "Optics", title: "Lenses", version: 1 };
  const requests: string[] = [];
  let fate: "answered" | "not carried out" | "not answered" | "timed out" =
    "answered";
  const fetching = vi
    .spyOn(window, "fetch")
    .mockImplementation(async (input, init) => {
      const request = new Request(
        input instanceof Request ? input : new URL(input, window.location.href),
        init,
      );
      requests.push(request.method);
      const tag = `"${String(kept.version)}"`;
      if (request.method === "PATCH") {
        const lost = new TypeError("Failed to fetch");
        if (fate === "not carried out") {
          throw lost;
        }
        if (request.headers.get("if-match") !== tag) {
          return Response.json(
            { status: 412, code: "precondition_failed" },
            { status: 412 },
          );
        }
        Object.assign(kept, await request.json());
        kept.version += 1;
        if (fate === "not answered") {
          throw lost;
        }
        if (fate === "timed out") {
          return new Response("Gateway Timeout", { status: 504 });
        }
      }
      return Response.json(
        { topic: kept.topic },
        { headers: { etag: `"${String(kept.version)}"` } },
      );
    });
  onTestFinished(() => fetching.mockRestore());
  const forms: Record<string, (topic: string) => Promise<unknown>> = {};
  const refusals: Record<string, number | undefined> = {};
  const held: { read?: Read } = {};
  function TopicForm({
    name,
    changing,
  }: {
    readonly name: string;
    readonly changing: Changing<{ readonly topic: string }>;
  }): ReactNode {
    const saving = useOperation();
    refusals[name] = saving.refusal?.status;
    forms[name] = async (topic) => {
      const saved = await saving.send<{ readonly topic: string }>(
        "PATCH",
        path,
        { body: { topic, note: undefined }, changes: changing.read },
      );
      if (saved !== undefined) {
        changing.onChanged(saved.value, saved.tag);
      }
      return saved?.value.topic;
    };
    return null;
  }
  function Topic(): ReactNode {
    const changing = useChanging(useLoaded<{ readonly topic: string }>(path));
    held.read = changing.read;
    return (
      <>
        <output>{changing.value?.topic}</output>
        <TopicForm name="first" changing={changing} />
        <TopicForm name="second" changing={changing} />
      </>
    );
  }
  const { host } = showScreen(<Topic />);
  const shown = () => host.querySelector("output")?.textContent;
  await expect.poll(shown).toBe("Optics");
  return {
    kept,
    shown,
    readAgain: () => held.read?.renew(),
    save: async (
      topic: string,
      as: typeof fate = "answered",
      name = "first",
    ) => {
      fate = as;
      requests.length = 0;
      const saved = await forms[name]?.(topic);
      await drawn();
      return { saved, refusal: refusals[name], requests: [...requests] };
    },
  };
}

/** platform/staff-interface/actions#Topic saved, and the answer lost */
test.for([
  ["not answered", 0],
  ["timed out", 504],
] as const)(
  "a change that was %s is found saved at the next press, and what is entered since is saved on it",
  async ([fate, refusal]) => {
    const { kept, shown, save } = await topicForm();
    expect(await save("Waves", fate)).toMatchObject({ refusal });
    expect(await save("Waves")).toEqual({
      saved: "Waves",
      refusal: undefined,
      requests: ["GET"],
    });
    expect(shown()).toBe("Waves");

    await save("Sound", fate);
    expect(await save("Light")).toEqual({
      saved: "Light",
      refusal: undefined,
      requests: ["GET", "PATCH"],
    });
    expect(kept.topic).toBe("Light");
  },
);

test("another form of the same finds a change whose answer was lost too", async () => {
  const { save } = await topicForm();
  await save("Waves", "not answered");
  expect(await save("Light", "answered", "second")).toMatchObject({
    saved: "Light",
    refusal: undefined,
  });
});

test("a change that was lost on its way is sent again as it was, and nothing is read before any other", async () => {
  const { save } = await topicForm();
  await save("Waves", "not carried out");
  expect(await save("Waves")).toMatchObject({
    saved: "Waves",
    requests: ["GET", "PATCH"],
  });
  expect(await save("Light")).toMatchObject({
    saved: "Light",
    requests: ["PATCH"],
  });
});

test("a change lost on its way after one whose answer was lost is sent again as it was", async () => {
  const { kept, save } = await topicForm();
  await save("Waves", "not answered");
  await save("Sound", "not carried out");
  expect(kept.topic).toBe("Waves");
  expect(await save("Sound")).toEqual({
    saved: "Sound",
    refusal: undefined,
    requests: ["GET", "PATCH"],
  });
});

/** platform/staff-interface/actions#Colleague's change after a lost answer */
test("what a colleague changed after a change was lost is told, and not written over unseen", async () => {
  const { kept, shown, save } = await topicForm();
  await save("Waves", "not carried out");
  Object.assign(kept, { topic: "Heat", version: 2 });
  expect(await save("Waves")).toMatchObject({ saved: undefined, refusal: 412 });
  expect(kept.topic).toBe("Heat");
  await expect.poll(shown).toBe("Heat");
  expect(await save("Waves")).toMatchObject({ saved: "Waves" });
});

test("a colleague's change is told once the screen has shown what became of the lost one", async () => {
  const { kept, readAgain, save } = await topicForm();
  await save("Waves", "not answered");
  await readAgain();
  await drawn();
  Object.assign(kept, { title: "Prisms", version: 3 });
  expect(await save("Light")).toMatchObject({ saved: undefined, refusal: 412 });
  expect(kept.topic).toBe("Waves");
});
