/** The answers accepted of what candidates type. */
import {
  type Asked,
  costOf,
  type Fault,
  isTooLong,
  type Place,
  type Stated,
} from "./asked.ts";

/** The most accepted answers that the platform takes of what is typed. */
export const MAX_ACCEPTED = 20;

/** The most characters of a number that the platform takes. */
const MAX_NUMBER = 30;

/** A number whose thousands are parted by another mark than its decimals. */
const PARTED = /^-?\d{1,3}(?:(?:[.\s]\d{3})+,|(?:[,\s]\d{3})+\.)\d+$/;

/** `text` with a hyphen for the minus sign that a word processor writes. */
function typedAs(text: string): string {
  return text.trim().replace("\u2212", "-");
}

/**
 * The number that `text` holds, written as a candidate may type it, as the
 * platform writes it: with a point before its decimals, every digit, and no
 * zero that says nothing. It is `undefined` where `text` holds none.
 */
function acceptedNumber(text: string): string | undefined {
  const typed = typedAs(text);
  if (typed.length > MAX_NUMBER) {
    return undefined;
  }
  const [, sign = "", whole, decimals = ""] =
    /^(-?)0*(\d+)(?:[.,](?=\d)(\d*?)0*)?$/.exec(
      PARTED.test(typed) ? typed.replaceAll(/[.,\s](?=.*[.,])/g, "") : typed,
    ) ?? [];
  if (whole === undefined) {
    return undefined;
  }
  const number = decimals === "" ? whole : `${whole}.${decimals}`;
  return number === "0" ? number : sign + number;
}

/** A number with three decimals, which some write thousands as. */
const MAYBE_THOUSANDS = /^-?[1-9]\d{0,2}[.,]\d{3}$/;

/**
 * What `text` counts as and what it would be without its separator, where it
 * may be meant as either.
 */
export function maybeThousands(
  text: string,
): { readonly value: number; readonly thousands: number } | undefined {
  const typed = typedAs(text);
  return MAYBE_THOUSANDS.test(typed)
    ? {
        value: Number(typed.replace(",", ".")),
        thousands: Number(typed.replace(/[.,]/, "")),
      }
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
  return accepted.flatMap((each, index) => {
    const isTaken =
      answer === "text"
        ? !isTooLong(each)
        : each.trim() === "" || acceptedNumber(each) !== undefined;
    return isTaken
      ? []
      : [
          {
            kind: answer === "text" ? "long" : "number",
            at: place(`accepted-${String(index)}`),
          },
        ];
  });
}

/**
 * `accepted` without each that counts as one before it: a text with other
 * capitals, or with its apostrophes in the other form, straight or curly.
 */
export function acceptedOnce(accepted: readonly string[]): readonly string[] {
  const counted = accepted.map((text) =>
    text.replaceAll(/[\u2018\u2019]/g, "'").toLowerCase(),
  );
  return accepted.filter(
    (_, index) => counted.indexOf(counted[index] ?? "") === index,
  );
}

/** The members of what is accepted by `asked`, which is whole. */
export function acceptedMembers({
  answer,
  accepted,
}: Pick<Asked, "answer" | "accepted">): Pick<Asked, "answer" | "accepted"> {
  const written = accepted
    .map((each) => each.trim())
    .filter((each) => each !== "")
    .map((each) =>
      answer === "number" ? (acceptedNumber(each) ?? each) : each,
    );
  return { answer, accepted: acceptedOnce(written) };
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
  return {
    answer,
    accepted: acceptedOnce(accepted),
    wrongCosts: costs?.toString() ?? "",
  };
}
