/** Taking a response from an item, to mark it or to adjudicate its marks. */
import type {
  Answer,
  ItemToMark,
  MarkingProgress,
  TakenResponse,
} from "@provatia/platform-client";

import { request } from "../../../api/api.ts";
import { useOperation } from "../../../api/operation.ts";
import type { Refusal } from "../../../api/refusal.tsx";
import { useNavigate, useNearing } from "../../../navigation/routing.tsx";

/** What a response is taken for. */
export type Purpose = "mark" | "adjudication";

/** The last segment of the path that takes a response for each purpose. */
const ENDPOINTS = {
  mark: "next-response",
  adjudication: "next-adjudication",
} as const satisfies Readonly<Record<Purpose, string>>;

/** The taking of responses of an examination. */
export interface Taking {
  /** Why the last take gave no response, if it gave none. */
  readonly refusal: Refusal | undefined;
  /**
   * Takes the next response of `item` for `purpose`, and shows its screen if
   * one is given; resolves with the answer, or with `undefined` while another
   * is awaited. Never rejects.
   */
  readonly take: (
    item: string,
    purpose: Purpose,
  ) => Promise<Answer<TakenResponse> | undefined>;
}

/** The taking of responses of the examination `examination`. */
export function useTaking(examination: string): Taking {
  const taking = useOperation();
  const navigate = useNavigate();
  const nearing = useNearing();
  return {
    refusal: taking.refusal,
    take: async (item, purpose) => {
      const key = encodeURIComponent(item);
      // The screen of a taken response loads while one is taken.
      nearing(`/examinations/${examination}/marking/${key}/taken`);
      const taken = await taking.answerTo<TakenResponse>(
        "POST",
        `/v1/examinations/${examination}/items/${key}/${ENDPOINTS[purpose]}`,
      );
      if (taken?.ok === true) {
        navigate(
          `/examinations/${examination}/marking/${key}/${taken.value.id}`,
        );
      }
      return taken;
    },
  };
}

/** How many responses of an item the marker can give each kind of mark. */
export function awaitingOf({
  responses,
}: ItemToMark): Readonly<Record<Purpose, number>> {
  return {
    mark: responses.awaiting_first_mark + responses.awaiting_second_mark,
    adjudication: responses.awaiting_adjudication,
  };
}

/**
 * Starts the marking of the examination `examination`: with its response
 * where one question of it is left to mark, and with the choice of one
 * otherwise.
 */
export function useStart(examination: string): {
  readonly start: () => Promise<void>;
} {
  const { take } = useTaking(examination);
  const navigate = useNavigate();
  return {
    start: async () => {
      const progress = await request<MarkingProgress>(
        "GET",
        `/v1/examinations/${examination}/marking-progress`,
      );
      const left = !progress.ok
        ? []
        : progress.value.items.flatMap((item) => {
            const awaiting = awaitingOf(item);
            return (["mark", "adjudication"] as const)
              .filter((purpose) => awaiting[purpose] > 0)
              .map((purpose) => ({ item: item.item, purpose }));
          });
      const [only] = left;
      const taken =
        only !== undefined && left.length === 1
          ? await take(only.item, only.purpose)
          : undefined;
      if (taken?.ok !== true) {
        // Its screen says what is left, or why nothing is read.
        navigate(`/examinations/${examination}/marking`);
      }
    },
  };
}
