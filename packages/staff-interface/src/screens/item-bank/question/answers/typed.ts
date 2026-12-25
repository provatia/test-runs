/** The answers accepted of what candidates type. */
import { enteredDecimal } from "../../../../language/entered-number.ts";
import {
  type Asked,
  costOf,
  type Fault,
  type Place,
  type Stated,
} from "./asked.ts";

/** The most accepted answers that the platform takes of what is typed. */
export const MAX_ACCEPTED = 20;

/** A number with three decimals, which some write thousands as. */
const MAYBE_THOUSANDS = /^-?[1-9]\d{0,2}[.,]\d{3}$/;

/**
 * What `text` counts as and what it would be without its separator, where it
 * may be meant as either.
 */
export function maybeThousands(
  text: string,
): { readonly value: number; readonly thousands: number } | undefined {
  const typed = text.trim();
  const value = enteredDecimal(typed);
  return MAYBE_THOUSANDS.test(typed) && typeof value === "number"
    ? { value, thousands: Number(typed.replace(/[.,]/, "")) }
    : undefined;
}

/** What the accepted answers of `asked` lack. */
export function acceptedFaults(
  { answer, accepted }: Pick<Asked, "answer" | "accepted">,
  place: Place,
): readonly Fault[] {
  if (accepted.every((each) => each.trim() === "")) {
    return [{ kind: "accepted", at: place("accepted-0") }];
  }
  return answer === "text"
    ? []
    : accepted.flatMap((each, index) =>
        each.trim() === "" || typeof enteredDecimal(each) === "number"
          ? []
          : [{ kind: "number", at: place(`accepted-${String(index)}`) }],
      );
}

/** The members of what is accepted by `asked`, which is whole. */
export function acceptedMembers({
  answer,
  accepted,
}: Pick<Asked, "answer" | "accepted">): Pick<Asked, "answer" | "accepted"> {
  return {
    answer,
    accepted: accepted
      .map((each) => each.trim())
      .filter((each) => each !== "")
      .map((each) =>
        answer === "number" ? enteredDecimal(each).toString() : each,
      ),
  };
}

/** The members of the typed answer to `asked`, which is whole. */
export function typedMembers(asked: Asked): object {
  return { ...acceptedMembers(asked), ...costOf(asked) };
}

/** What a draft holds of the typed answer of `question`. */
export function typedOf({
  answer,
  accepted,
  wrong_costs: costs,
}: Stated<"typed">): Partial<Asked> {
  return { answer, accepted, wrongCosts: costs?.toString() ?? "" };
}
