/** The answers accepted of what candidates type. */
import { writtenDecimal } from "../../../../language/entered-number.ts";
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

/** A whole number of more than the 15 digits that the platform takes. */
const MANY_DIGITS = /^-?\d{16,}$/;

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

/** What keeps `text` from being accepted as an `answer`. */
function faultOf(
  text: string,
  answer: Asked["answer"],
): "long" | "number" | "digits" | undefined {
  if (answer === "text") {
    return isTooLong(text) ? "long" : undefined;
  }
  if (text.trim() === "") {
    return undefined;
  }
  const number = acceptedNumber(text);
  if (MANY_DIGITS.test(number ?? typedAs(text))) {
    return "digits";
  }
  return number === undefined ? "number" : undefined;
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
    const kind = faultOf(each, answer);
    return kind === undefined
      ? []
      : [{ kind, at: place(`accepted-${String(index)}`) }];
  });
}

/**
 * What the platform scores `text` by: "Straße" as "STRASSE", and an accent
 * however it is written. The dotless "ı" of Turkish is no "i", though both have
 * the capital "I".
 */
function scoredAs(text: string): string {
  return text
    .normalize("NFD")
    .replaceAll(/[^\u0131]+/g, (part) => part.toLowerCase().toUpperCase());
}

/** The dashes, and the minus sign, that the platform takes for a hyphen. */
const DASHES = Array.from("\u2010\u2011\u2012\u2013\u2014\u2015\u2212\uff0d");

/** The marks that the platform takes for an apostrophe wherever it stands. */
const APOSTROPHES = Array.from(
  "\u2018\u2019\u201b\u02bb\u02bc\u02be\u02bf\u2032\uff07",
);

/**
 * What the platform scores as `text`: itself, and the forms that it adds, with
 * a straight or a curly apostrophe and any dash, or with a hyphen and any
 * apostrophe.
 */
function scoredWith(text: string): readonly string[] {
  const typed = text
    .replaceAll(new RegExp(`[${APOSTROPHES.join("")}]`, "g"), "'")
    .replaceAll(new RegExp(`[${DASHES.join("")}]`, "g"), "-");
  const dashed = [typed, typed.replaceAll("'", "\u2019")].flatMap((form) =>
    ["-", ...DASHES].flatMap((dash) => [
      form.replaceAll("-", dash),
      form.replaceAll(/(?<=\s)-(?=\s)/g, dash),
    ]),
  );
  const marked = APOSTROPHES.map((mark) => typed.replaceAll("'", mark));
  return [text, ...dashed, ...marked].map(scoredAs);
}

/** `accepted` without each that is scored with one before it. */
function acceptedOnce(accepted: readonly string[]): readonly string[] {
  return accepted.filter(
    (text, index) =>
      !accepted
        .slice(0, index)
        .some((before) => scoredWith(before).includes(scoredAs(text))),
  );
}

/** What a draft holds of the stored right answers `accepted`, an `answer`. */
export function acceptedAs(
  answer: Asked["answer"],
  accepted: readonly string[],
): readonly string[] {
  const once = acceptedOnce(accepted);
  return answer === "number" ? once.map(writtenDecimal) : once;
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
    accepted: acceptedAs(answer, accepted),
    wrongCosts: writtenDecimal(costs),
  };
}
