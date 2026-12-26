/**
 * A stand-in for the kernel that records what it applies, as the
 * requirements "Conflict detection" and "Saved responses" of
 * kernel/candidate-session state it: a revision for each item, and every
 * save identifier applied, known again whatever has changed since. It
 * answers at once; `unreliable-network.ts` stands between it and a page.
 */
import type { ItemKey, ResponseId, SubmitItem } from "@provatia/kernel-client";
import { jsonResponse } from "@provatia/kernel-testing/responses";

import {
  ATTEMPT,
  FIRST_ITEM,
  movesFrom,
  RESPONSE,
  SECOND_ITEM,
} from "./scripted-kernel.ts";

/** A response the kernel applied. */
interface Applied {
  readonly item: ItemKey;
  readonly value: string;
}

/** What the kernel keeps of an item. */
interface Item {
  revision: number;
  value: string | undefined;
  readonly saves: Set<string>;
}

/** A request as the kernel receives it. */
export interface ReceivedRequest {
  readonly method: string;
  readonly url: URL;
  readonly body: unknown;
}

/** The response whose value is the identifier `value`; NULL without one. */
export function identifier(value: string | undefined) {
  return { base: value === undefined ? null : { identifier: value } };
}

/** The body of a save of the stand-in's one response. */
interface SaveBody {
  readonly save: string;
  readonly revision: number;
  readonly responses: Readonly<
    Record<ResponseId, { readonly base: { readonly identifier: string } }>
  >;
}

/**
 * The refusal of a request with `code`: 409, in conflict with the attempt,
 * unless `members` holds another status.
 */
function problem(
  code: string,
  members: { status?: number; current_revision?: number } = {},
): Response {
  const { status = 409 } = members;
  return jsonResponse(
    {
      type: "about:blank",
      title: "Refused",
      status,
      code,
      detail: code,
      ...members,
    },
    status,
    "application/problem+json",
  );
}

export class RecordingKernel {
  /** The identifiers of the submissions made. */
  readonly submissions = new Set<string>();
  /** The identifiers of the moves made. */
  readonly moves = new Set<string>();
  /** The identifiers of the breaks started. */
  readonly breaks = new Set<string>();
  /** The responses applied, in order. */
  readonly applied: Applied[] = [];
  /**
   * Whether the response of each item is that of a portable custom
   * interaction, whose state is the identifier it recorded.
   */
  readonly #isPortable: boolean;
  /** The values no save may hold, as one over the length allowed. */
  readonly #refused: ReadonlySet<string>;
  readonly #items = new Map<ItemKey, Item>(
    [FIRST_ITEM, SECOND_ITEM].map((item) => [
      item,
      { revision: 0, value: undefined, saves: new Set() },
    ]),
  );
  #position = FIRST_ITEM;
  #state: "in_progress" | "suspended" | "completed" = "in_progress";
  /** The identifier of the break the candidate is on. */
  #break: string | undefined;
  #version = 1;
  readonly #followers = new Set<() => void>();

  constructor(isPortable = false, refused: readonly string[] = []) {
    this.#isPortable = isPortable;
    this.#refused = new Set(refused);
  }

  get state() {
    return this.#state;
  }

  /** Whether the candidate is on a break. */
  get isOnBreak(): boolean {
    return this.#break !== undefined;
  }

  /** Whether the kernel takes `value` as a response. */
  takes(value: string): boolean {
    return !this.#refused.has(value);
  }

  /** The response recorded for `item`. */
  recorded(item: ItemKey): string | undefined {
    return this.#item(item).value;
  }

  /** Suspends or resumes an open attempt, or ends it, as a client does. */
  change(state: "in_progress" | "suspended" | "completed"): void {
    if (
      this.#state !== "completed" &&
      (this.#state !== state || this.isOnBreak)
    ) {
      this.#state = state;
      this.#break = undefined;
      this.#advance();
    }
  }

  /** Records `value` for the item at the position, from another page. */
  answerElsewhere(value: string): void {
    if (this.#state === "in_progress") {
      this.#apply(this.#position, `elsewhere-${value}`, value);
    }
  }

  /** The answer to `request`. */
  async answer({ method, url, body }: ReceivedRequest): Promise<Response> {
    const route = `${method} ${url.pathname.replace(`/v1/attempts/${ATTEMPT}`, "")}`;
    const [, item, change] = /^POST \/items\/([^/]+)\/(\w+)$/.exec(route) ?? [];
    if (item !== undefined) {
      return change === "submission"
        ? this.#submit(item as ItemKey, body as SubmitItem)
        : this.#save(item as ItemKey, body as SaveBody);
    }
    switch (route) {
      case "GET /v1/candidate-session":
        return jsonResponse({ attempt: ATTEMPT, supports: {} });
      case "GET /state":
        if (Number(url.searchParams.get("seen") ?? -1) === this.#version) {
          await this.#changed(Number(url.searchParams.get("wait")));
        }
        return jsonResponse(this.#status());
      case "GET /item":
        return this.#refusal() ?? jsonResponse(this.#view());
      case "POST /moves":
        return this.#move(
          body as { save: string; from: ItemKey; move: string },
        );
      case "POST /break":
        return this.#takeBreak((body as { save: string }).save);
      case "POST /return":
        return this.#returnFromBreak((body as { break: string }).break);
      case "POST /end":
        return this.#refusal() ?? this.#end();
      case "GET /review":
        return jsonResponse({
          ...this.#status(),
          result_status: "final",
          review_policy: "none",
          test_feedback: [],
          items: [],
          not_presented: [],
          not_reviewable: [],
          asset_urls_valid_seconds: 100_000,
        });
      default:
        throw new Error(`the stand-in answers no ${route}`);
    }
  }

  #item(item: ItemKey): Item {
    const kept = this.#items.get(item);
    if (kept === undefined) {
      throw new Error(`the attempt has no item ${item}`);
    }
    return kept;
  }

  #apply(item: ItemKey, save: string, value: string): void {
    const kept = this.#item(item);
    kept.revision += 1;
    kept.value = value;
    kept.saves.add(save);
    this.applied.push({ item, value });
  }

  #save(item: ItemKey, { save, revision, responses }: SaveBody): Response {
    const kept = this.#item(item);
    const given = responses[RESPONSE];
    if (given === undefined) {
      throw new Error(`the save ${save} holds no response`);
    }
    if (!kept.saves.has(save)) {
      const refusal = this.#refusal() ?? this.#stale(kept, revision);
      if (refusal !== undefined) {
        return refusal;
      }
      const value = given.base.identifier;
      if (!this.takes(value)) {
        return problem("invalid_response", { status: 422 });
      }
      this.#apply(item, save, value);
    }
    return jsonResponse({
      ...this.#status(),
      item,
      revision: kept.revision,
      responses: { [RESPONSE]: identifier(kept.value) },
    });
  }

  #submit(item: ItemKey, { save, revision }: SubmitItem): Response {
    const kept = this.#item(item);
    if (!this.submissions.has(save)) {
      const refusal = this.#refusal() ?? this.#stale(kept, revision);
      if (refusal !== undefined) {
        return refusal;
      }
      kept.revision += 1;
      this.submissions.add(save);
    }
    return jsonResponse(this.#status());
  }

  #move({
    save,
    from,
    move,
  }: {
    save: string;
    from: ItemKey;
    move: string;
  }): Response {
    const refusal = this.#refusal();
    if (refusal !== undefined) {
      return refusal;
    }
    if (this.moves.has(save)) {
      return jsonResponse(this.#view());
    }
    if (from !== this.#position) {
      return problem("stale_position");
    }
    const to = move === "next" ? SECOND_ITEM : FIRST_ITEM;
    if (to === from) {
      return problem("move_not_allowed");
    }
    this.moves.add(save);
    this.#position = to;
    this.#advance();
    return jsonResponse(this.#view());
  }

  #takeBreak(save: string): Response {
    if (!this.isOnBreak && !this.breaks.has(save)) {
      const refusal = this.#refusal();
      if (refusal !== undefined) {
        return refusal;
      }
      this.breaks.add(save);
      this.#state = "suspended";
      this.#break = save;
      this.#advance();
    }
    return jsonResponse(this.#status());
  }

  #returnFromBreak(ended: string): Response {
    if (this.#break === ended) {
      this.change("in_progress");
    } else if (!this.isOnBreak) {
      const refusal = this.#refusal();
      if (refusal !== undefined) {
        return refusal;
      }
    }
    return jsonResponse(this.#status());
  }

  #end(): Response {
    this.change("completed");
    return jsonResponse(this.#status());
  }

  /** The refusal of a request that needs the attempt in progress. */
  #refusal(): Response | undefined {
    switch (this.#state) {
      case "in_progress":
        return undefined;
      case "suspended":
        return problem("attempt_suspended");
      case "completed":
        return problem("attempt_not_in_progress");
    }
  }

  #stale(kept: Item, revision: number): Response | undefined {
    return revision === kept.revision
      ? undefined
      : problem("stale_revision", { current_revision: kept.revision });
  }

  #status() {
    return {
      attempt: ATTEMPT,
      state: this.#state,
      version: this.#version,
      ...(this.#state === "completed" ? {} : { position: this.#position }),
      position_change: this.#state === "completed" ? "ended" : "moved",
      awaiting_stage: false,
      remaining_times: [],
      time_warning_minutes: [],
      ...(this.#state === "completed"
        ? {}
        : {
            breaks: this.isOnBreak ? { current: this.#break } : {},
          }),
    };
  }

  #view() {
    const { revision, value } = this.#item(this.#position);
    return {
      ...this.#status(),
      item: this.#position,
      number: this.#position === FIRST_ITEM ? 1 : 2,
      test_part_last_number: 2,
      markup: "<qti-assessment-item/>",
      stimuli: [],
      rubric_blocks: [],
      revision,
      responses: { [RESPONSE]: identifier(value) },
      portable_custom_interactions: this.#isPortable
        ? [
            {
              response_identifier: RESPONSE,
              properties: {},
              template_variables: {},
              context_variables: {},
              modules: {},
              ...(value === undefined ? {} : { state: value }),
            },
          ]
        : [],
      moves: movesFrom(this.#position, [FIRST_ITEM, SECOND_ITEM]),
      item_state: "interacting",
      comments_allowed: false,
      asset_urls_valid_seconds: 100_000,
    };
  }

  #advance(): void {
    this.#version += 1;
    for (const follower of [...this.#followers]) {
      follower();
    }
  }

  /** Resolves once the version advances, or after `seconds`. */
  #changed(seconds: number): Promise<void> {
    return new Promise((resolve) => {
      const done = () => {
        // eslint-disable-next-line @typescript-eslint/no-use-before-define -- the timer and a change each end the other
        clearTimeout(timer);
        this.#followers.delete(done);
        resolve();
      };
      const timer = setTimeout(done, seconds * 1000);
      this.#followers.add(done);
    });
  }
}
