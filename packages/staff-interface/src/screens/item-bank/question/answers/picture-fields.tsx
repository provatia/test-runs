/** Places on a picture that candidates choose, or put words on. */
import { type ReactNode, useId } from "react";

import { Choice } from "../../../../components/index.ts";
import { questionStrings } from "../../../../locales/part-strings.ts";
import { Bank, BankRows, RightWord } from "./bank-fields.tsx";
import { choosesNoMoreThanRight } from "./choose.ts";
import { PicturePlaces } from "./picture-places.tsx";
import { choosesOne, rightPlaces } from "./picture.ts";
import type { AnswersProps, RowsProps } from "./props.ts";
import { Choose, PointsForField } from "./rows.tsx";

/** The places of `draft` to choose, each after the mark that makes it right. */
export function Places({
  draft: { picture, language, spent = [] },
  place,
  faults,
  onChange,
}: AnswersProps): ReactNode {
  const { onPicture } = questionStrings.useStrings();
  const group = useId();
  const isOne = choosesOne(picture);
  const rights = rightPlaces(picture);
  const isRefused = faults.at(place("places-right")).errorMessage !== undefined;
  return (
    <PicturePlaces
      picture={picture}
      spent={spent}
      language={language}
      description={
        isOne ? onPicture.placesDescription : onPicture.placesOfSeveral
      }
      isOne={isOne}
      place={place}
      faults={faults}
      before={({ id }, number) => (
        <Choice
          type={isOne ? "radio" : "checkbox"}
          label={onPicture.isRight(number)}
          isLabelHidden
          isSelected={rights.includes(id)}
          isDisabled={false}
          isInvalid={!isOne && isRefused}
          describedBy={undefined}
          name={group}
          value={id}
          onChange={(isRight) => {
            const others = isOne ? [] : rights.filter((right) => right !== id);
            onChange({
              picture: {
                ...picture,
                rights: isRight ? [...others, id] : others,
              },
            });
          }}
        />
      )}
      onChange={(changed) => onChange({ picture: changed })}
    />
  );
}

/** How many places of `draft` are chosen, and what the points are for. */
export function PlaceRows(props: RowsProps): ReactNode {
  const { draft, onChange } = props;
  const { picture } = draft;
  return (
    <>
      {choosesOne(picture) && !choosesNoMoreThanRight(draft) ? null : (
        <PointsForField {...props} />
      )}
      <Choose
        {...props}
        draft={{ ...draft, choose: picture.choose }}
        onChange={({ choose = picture.choose }) => {
          onChange({ picture: { ...picture, choose } });
        }}
      />
    </>
  );
}

/** The places of `draft` to put words on, each with the word that is right. */
export function Labels({
  draft: { picture, language, spent = [] },
  place,
  faults,
  onChange,
}: AnswersProps): ReactNode {
  const { onPicture } = questionStrings.useStrings();
  const { bank, places } = picture;
  return (
    <PicturePlaces
      picture={picture}
      spent={spent}
      language={language}
      description={onPicture.placesToLabel}
      place={place}
      faults={faults}
      after={({ id, word }, number) => (
        <div id={place(`place-${id}-word`)}>
          <RightWord
            label={onPicture.wordOf(number)}
            bank={bank}
            language={language}
            value={word}
            onChange={(chosen) => {
              onChange({
                picture: {
                  ...picture,
                  places: places.map((one) =>
                    one.id === id ? { ...one, word: chosen } : one,
                  ),
                },
              });
            }}
            {...faults.at(place(`place-${id}-word`))}
          />
        </div>
      )}
      onChange={(changed) => onChange({ picture: changed })}
    >
      <Bank
        bank={bank}
        taken={[...places.flatMap(({ id, word }) => [id, word]), ...spent]}
        description={onPicture.bankDescription}
        language={language}
        place={place}
        faults={faults}
        onChange={(changed) => {
          onChange({ picture: { ...picture, bank: changed } });
        }}
      />
    </PicturePlaces>
  );
}

/** The order and the use of the words of `draft`, and its points. */
export function LabelRows(props: RowsProps): ReactNode {
  const {
    draft: { picture, language },
    onChange,
  } = props;
  return (
    <>
      <BankRows
        bank={picture.bank}
        language={language}
        onChange={(bank) => onChange({ picture: { ...picture, bank } })}
      />
      <PointsForField {...props} />
    </>
  );
}
