/** A picture with places on it, which candidates choose or put words on. */
import { isBlank } from "../words.ts";
import {
  type Asked,
  type DraftPicture,
  type DraftPlace,
  type Fault,
  type Place,
  pointsForOf,
  type Stated,
  whole,
} from "./asked.ts";
import { bankFaults, bankMember, bankOf, isInBank } from "./bank.ts";
import { chooseFaults, chooseMembers, chooseOf } from "./choose.ts";
import { drawnName } from "./names.ts";
import { boxOf, rescaled, type Shape, type Size } from "./shapes.ts";

/** The most places on a picture that the platform takes. */
export const MAX_PLACES = 50;

/** The characters of the name of a place at most. */
const MAX_NAME_CHARACTERS = 200;

/** No picture yet, of which one place will be chosen. */
export const NO_PICTURE: DraftPicture = {
  description: "",
  width: 0,
  height: 0,
  isMeasured: false,
  places: [],
  rights: [],
  choose: { least: "", greatest: "1", text: "" },
  bank: { words: [], shown: [] },
};

/**
 * `picture` with a place of the shape `shape` after its others, and its `id`,
 * which is none of `spent`.
 */
export function withPlace(
  picture: DraftPicture,
  shape: Shape,
  spent: readonly string[] = [],
): { readonly id: string; readonly picture: DraftPicture } {
  const { places, bank } = picture;
  const id = drawnName([
    ...[...places, ...bank.words].map((each) => each.id),
    ...spent,
  ]);
  return {
    id,
    picture: { ...picture, places: [...places, { id, name: "", shape }] },
  };
}

/** `picture` without its place `id`. */
export function withoutPlace(picture: DraftPicture, id: string): DraftPicture {
  return {
    ...picture,
    places: picture.places.filter((place) => place.id !== id),
    rights: picture.rights.filter((right) => right !== id),
  };
}

/**
 * `picture` once its file was found to be of `size`: its places stand where
 * they stood on the picture before it.
 */
export function measured(picture: DraftPicture, size: Size): DraftPicture {
  return {
    ...picture,
    ...size,
    isMeasured: true,
    places: picture.places.map((place) => ({
      ...place,
      shape: rescaled(place.shape, picture, size),
    })),
  };
}

/** Whether candidates choose one place of `picture` at most. */
export function choosesOne({ choose }: DraftPicture): boolean {
  return whole(choose.greatest) === 1;
}

/** The `id` of each place of `picture` that is right, in their order. */
export function rightPlaces(picture: DraftPicture): readonly string[] {
  const { places, rights } = picture;
  const right = places.map(({ id }) => id).filter((id) => rights.includes(id));
  return choosesOne(picture) ? right.slice(0, 1) : right;
}

/** What the picture itself lacks. */
function pictureFaults(
  { file, isMeasured, description }: DraftPicture,
  place: Place,
): readonly Fault[] {
  if (file === undefined || !isMeasured) {
    return [{ kind: "picture", at: place("picture") }];
  }
  return isBlank(description)
    ? [{ kind: "pictureShows", at: place("picture-shows") }]
    : [];
}

/** What the places of a picture lack, each looked at by `ofEach` as well. */
function placesFaults(
  { places, isMeasured }: DraftPicture,
  place: Place,
  ofEach: (one: DraftPlace) => readonly Fault[],
): readonly Fault[] {
  return isMeasured && places.length === 0
    ? [{ kind: "places", at: place("places") }]
    : places.flatMap((one) => {
        const name = one.name.trim();
        return [
          ...(name === "" || name.length > MAX_NAME_CHARACTERS
            ? [
                {
                  kind: "placeName",
                  at: place(`place-${one.id}-name`),
                } as const,
              ]
            : []),
          ...ofEach(one),
        ];
      });
}

/** The member that states the picture itself. */
function pictureMember({
  file,
  description,
  width,
  height,
}: DraftPicture): object {
  return { picture: { file, description: description.trim(), width, height } };
}

/**
 * `places` as a reader finds them, row by row from the top and each from the
 * left, since authors draw the right one first. One that begins beneath the
 * middle of the first of a row begins another.
 */
function inReadingOrder(places: readonly DraftPlace[]): readonly DraftPlace[] {
  const boxed = places.map((place) => ({ place, box: boxOf(place.shape) }));
  const rows: (typeof boxed)[] = [];
  let middle = -Infinity;
  for (const each of boxed.toSorted(
    (one, next) => one.box.top - next.box.top,
  )) {
    if (each.box.top > middle) {
      rows.push([]);
      middle = each.box.top + each.box.height / 2;
    }
    rows.at(-1)?.push(each);
  }
  return rows.flatMap((row) =>
    row
      .toSorted((one, next) => one.box.left - next.box.left)
      .map(({ place }) => place),
  );
}

/** `place` as the API takes it, but for what is right on it. */
function placeMember({ id, name, shape }: DraftPlace): object {
  return { id, name: name.trim(), ...shape };
}

/** What a draft holds of `picture`, which was measured as it was stored. */
function pictureOf(picture: Stated<"labels" | "places">["picture"]) {
  return { ...NO_PICTURE, ...picture, isMeasured: true };
}

/** What the places to choose of `asked` lack. */
export function placeFaults(asked: Asked, place: Place): readonly Fault[] {
  const { picture } = asked;
  const { places, choose } = picture;
  const right = rightPlaces(picture).length;
  return [
    ...pictureFaults(picture, place),
    ...(places.length > 0 && right === 0
      ? [{ kind: "rightPlace", at: place("places-right") } as const]
      : []),
    ...placesFaults(picture, place, () => []),
    ...(places.length === 0
      ? []
      : chooseFaults({ ...asked, choose }, places.length, right, place)),
  ];
}

/** The members of the places to choose of `asked`, which is whole. */
export function placeMembers(asked: Asked): object {
  const { picture } = asked;
  const right = rightPlaces(picture);
  return {
    ...pictureMember(picture),
    places: inReadingOrder(picture.places).map(placeMember),
    right,
    ...pointsForOf(asked),
    ...chooseMembers({ ...asked, choose: picture.choose }, right.length),
  };
}

/** What a draft holds of the places to choose of `question`. */
export function placesOf(question: Stated<"places">): Partial<Asked> {
  return {
    picture: {
      ...pictureOf(question.picture),
      places: question.places.map(({ id, name, ...shape }) => ({
        id,
        name,
        shape,
      })),
      rights: question.right,
      choose: chooseOf(question.choose),
    },
    pointsFor: question.points_for ?? "all",
  };
}

/** What the picture to label of `asked` lacks. */
export function labelFaults(
  { picture }: Asked,
  place: Place,
): readonly Fault[] {
  const { bank } = picture;
  return [
    ...pictureFaults(picture, place),
    ...bankFaults(bank, place),
    ...placesFaults(picture, place, ({ id, word }) =>
      isInBank(bank, word)
        ? []
        : [{ kind: "placeWord", at: place(`place-${id}-word`) }],
    ),
  ];
}

/** The members of the picture to label of `asked`, which is whole. */
export function labelMembers(asked: Asked): object {
  const { picture } = asked;
  const { bank, places } = picture;
  return {
    ...pictureMember(picture),
    ...bankMember(
      bank,
      places.map(({ word }) => word),
    ),
    places: inReadingOrder(places).map((place) => ({
      ...placeMember(place),
      right: place.word,
    })),
    ...pointsForOf(asked),
  };
}

/** What a draft holds of the picture to label of `question`. */
export function labelsOf(question: Stated<"labels">): Partial<Asked> {
  return {
    picture: {
      ...pictureOf(question.picture),
      places: question.places.map(({ id, name, right, ...shape }) => ({
        id,
        name,
        shape,
        word: right,
      })),
      bank: bankOf(question.bank),
    },
    pointsFor: question.points_for ?? "all",
  };
}
