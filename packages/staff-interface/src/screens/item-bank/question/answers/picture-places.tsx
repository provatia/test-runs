/**
 * A picture, and the places on it. A place is drawn, moved, and sized by a
 * pointer, by the arrow keys, or by its position in percent, and each has a
 * name, by which a screen reader calls it.
 */
import "./picture-places.css";
import {
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { flushSync } from "react-dom";

import { RefusalNotice } from "../../../../api/refusal.tsx";
import {
  describedBy,
  FieldNotes,
  useFieldIds,
} from "../../../../components/field-parts.tsx";
import {
  Button,
  FileField,
  Notice,
  TextField,
  useStableCallback,
} from "../../../../components/index.ts";
import { AddButtons } from "../../../../forms/add-buttons.tsx";
import { useRemoval } from "../../../../forms/form.tsx";
import { enteredDecimal } from "../../../../language/entered-number.ts";
import { questionStrings } from "../../../../locales/question/strings.ts";
import { textEditorStrings } from "../../../../locales/text-editor/strings.ts";
import type { Faults } from "../faults.ts";
import { useAddressOf, useStoring } from "../files.tsx";
import { directionOf } from "../text/direction.ts";
import type { DraftPicture, DraftPlace, Place } from "./asked.ts";
import { DrawnShape, PlaceNumber, SizeHandle } from "./drawn-place.tsx";
import { MAX_PLACES, measured, withoutPlace, withPlace } from "./picture.ts";
import {
  type Box,
  boxOf,
  type DrawnKind,
  movedTo,
  newShape,
  percentOf,
  type Shape,
  shapeIn,
  sizedTo,
  stepOf,
} from "./shapes.ts";

/** The files taken as a picture. */
const PICTURES = ["image/jpeg", "image/png"];

/** What an arrow key adds from left to right, and from top to bottom. */
const ARROWS: Readonly<Record<string, readonly [number, number]>> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/** A pointer that is down on the picture. */
interface Held {
  /** Where it went down, in pixels of the picture. */
  readonly x: number;
  readonly y: number;
  /** What it does, and the place it does it to, if there is one yet. */
  readonly does: "draw" | "move" | "size";
  readonly one?: DraftPlace;
}

/** A field that holds a side of a place in percent of the picture. */
function PercentField({
  label,
  percent,
  onEnter,
  onLeave,
}: {
  readonly label: string;
  readonly percent: number;
  readonly onEnter: (percent: number) => void;
  /** Called once the field is left, which then shows what the place has. */
  readonly onLeave: () => void;
}): ReactNode {
  const [typed, setTyped] = useState<string>();
  return (
    <div
      onBlur={() => {
        if (typed !== undefined) {
          setTyped(undefined);
          onLeave();
        }
      }}
    >
      <TextField
        label={label}
        inputMode="decimal"
        autoComplete="off"
        value={typed ?? String(percent)}
        onChange={(text) => {
          setTyped(text);
          const entered = enteredDecimal(text);
          if (typeof entered === "number") {
            onEnter(entered);
          }
        }}
      />
    </div>
  );
}

/** The properties of a picture with places on it. */
interface PicturePlacesProps {
  readonly picture: DraftPicture;
  /** Each `id` that no place added has. */
  readonly spent: readonly string[];
  /** The language the names are written in. */
  readonly language: string;
  /** What is done with the places, shown over their names. */
  readonly description: string;
  /** Whether the marks before the names are radio buttons. */
  readonly isOne?: boolean;
  readonly place: Place;
  readonly faults: Faults;
  /** What stands before the name of a place, and under it. */
  readonly before?: (one: DraftPlace, number: number) => ReactNode;
  readonly after?: (one: DraftPlace, number: number) => ReactNode;
  /** What stands between the picture and the names. */
  readonly children?: ReactNode;
  readonly onChange: (picture: DraftPicture) => void;
}

/** A picture, its description, and the places on it with their names. */
export function PicturePlaces({
  picture,
  spent,
  language,
  description,
  isOne = false,
  place,
  faults,
  before,
  after,
  children,
  onChange,
}: PicturePlacesProps): ReactNode {
  const words = questionStrings.useStrings();
  const { describe, describePurpose, storing } = textEditorStrings.useStrings();
  const { onPicture } = words;
  const ids = useFieldIds();
  const listIds = useFieldIds();
  const addressOf = useAddressOf();
  const { store, isPending, refusal } = useStoring();
  const [adding, removeOne] = useRemoval<HTMLDivElement>();
  const frame = useRef<HTMLDivElement>(null);
  const held = useRef<Held>(undefined);
  /** The place that takes the focus, which appears after it is added. */
  const sought = useRef<string>(undefined);
  /** A shape while a pointer changes it, of a place or of one being drawn. */
  const [changing, setChanging] = useState<{ id?: string; shape: Shape }>();
  const [selected, setSelected] = useState<string>();
  const [isUnread, setIsUnread] = useState(false);
  const [said, setSaid] = useState("");

  const { file, places, isMeasured } = picture;
  const address = file === undefined ? undefined : addressOf(file);
  const shown = places.find(({ id }) => id === selected) ?? places[0];
  const isFull = places.length >= MAX_PLACES;
  const markOf = (id: string) => place(`mark-${id}`);

  useLayoutEffect(() => {
    if (sought.current !== undefined) {
      document.getElementById(markOf(sought.current))?.focus();
      sought.current = undefined;
    }
  });

  const percentsOf = (shape: Shape): Box => {
    const { left, top, width, height } = boxOf(shape);
    return {
      left: percentOf(left, picture.width),
      top: percentOf(top, picture.height),
      width: percentOf(width, picture.width),
      height: percentOf(height, picture.height),
    };
  };
  const say = (number: number, shape: Shape) => {
    const { left, top, width, height } = percentsOf(shape);
    setSaid(onPicture.standsAt(number, left, top, width, height));
  };
  const change = (id: string, changed: Partial<DraftPlace>) => {
    onChange({
      ...picture,
      places: places.map((one) =>
        one.id === id ? { ...one, ...changed } : one,
      ),
    });
  };
  const reshape = (id: string, shape: Shape) => {
    change(id, { shape });
    say(places.findIndex((one) => one.id === id) + 1, shape);
  };
  const add = (shape: Shape) => {
    const { id, picture: added } = withPlace(picture, shape, spent);
    sought.current = id;
    setSelected(id);
    say(places.length + 1, shape);
    onChange(added);
  };
  // What was typed while the file was stored is kept.
  const take = useStableCallback((name: string) => {
    onChange({ ...picture, file: name, isMeasured: false });
  });

  const letGo = () => {
    held.current = undefined;
    setChanging(undefined);
  };
  /** Where the pointer of `event` is, in pixels of the picture. */
  const pointOf = ({ clientX, clientY }: PointerEvent) => {
    const { left, top, width, height } =
      frame.current?.getBoundingClientRect() ?? new DOMRect(0, 0, 1, 1);
    return {
      x: ((clientX - left) / width) * picture.width,
      y: ((clientY - top) / height) * picture.height,
    };
  };
  /** The shape that the pointer of `event` has made since it went down. */
  const shapeAt = (
    { x, y, does, one }: Held,
    event: PointerEvent,
  ): Shape | undefined => {
    const to = pointOf(event);
    if (one === undefined) {
      const [toX, toY] = [
        Math.min(Math.max(to.x, 0), picture.width),
        Math.min(Math.max(to.y, 0), picture.height),
      ];
      const across = Math.abs(toX - x);
      const down = Math.abs(toY - y);
      // A press that slipped draws nothing.
      if (across < stepOf(picture.width) || down < stepOf(picture.height)) {
        return undefined;
      }
      // Whoever has added a circle draws circles after it.
      const isCircle = places.at(-1)?.shape.shape === "circle";
      const width = isCircle ? Math.min(across, down) : across;
      const height = isCircle ? width : down;
      return shapeIn(
        isCircle ? "circle" : "rectangle",
        {
          left: toX < x ? x - width : x,
          top: toY < y ? y - height : y,
          width,
          height,
        },
        picture,
      );
    }
    const box = boxOf(one.shape);
    if (does === "move") {
      return movedTo(
        one.shape,
        { left: box.left + to.x - x, top: box.top + to.y - y },
        picture,
      );
    }
    const width = box.width + to.x - x;
    const height = box.height + to.y - y;
    return one.shape.shape === "circle"
      ? sizedTo(one.shape, { width: Math.max(width, height) }, picture)
      : sizedTo(one.shape, { width, height }, picture);
  };
  const onPointerDown = (event: PointerEvent<HTMLDivElement>) => {
    const target = event.target as Element;
    const mark = target.closest<SVGElement>(".staff-picture-place");
    const one = places.find(({ id }) => markOf(id) === mark?.id);
    // A finger on the picture scrolls the page, and on a place moves it.
    const isDrawn = one !== undefined || event.pointerType !== "touch";
    if (event.button !== 0 || !isMeasured || !isDrawn) {
      return;
    }
    if (one === undefined && isFull) {
      return;
    }
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    mark?.focus({ preventScroll: true });
    held.current = {
      ...pointOf(event),
      ...(one === undefined
        ? { does: "draw" }
        : {
            does:
              target.closest(".staff-picture-handle") === null
                ? "move"
                : "size",
            one,
          }),
    };
  };
  const onPointerMove = (event: PointerEvent) => {
    if (held.current !== undefined) {
      const { one } = held.current;
      const shape = shapeAt(held.current, event);
      setChanging(shape && { ...(one && { id: one.id }), shape });
    }
  };
  const onPointerUp = (event: PointerEvent) => {
    if (held.current === undefined) {
      return;
    }
    const { x, y, one } = held.current;
    const to = pointOf(event);
    const shape = shapeAt(held.current, event);
    letGo();
    if (shape === undefined || (to.x === x && to.y === y)) {
      return;
    }
    if (one === undefined) {
      add(shape);
    } else {
      reshape(one.id, shape);
    }
  };
  const onKeyDown = (event: KeyboardEvent, { id, shape }: DraftPlace) => {
    if (event.key === "Escape") {
      letGo();
    }
    const arrow = ARROWS[event.key];
    if (arrow === undefined || event.altKey || event.ctrlKey || event.metaKey) {
      return;
    }
    event.preventDefault();
    const across = arrow[0] * stepOf(picture.width);
    const down = arrow[1] * stepOf(picture.height);
    const { left, top, width, height } = boxOf(shape);
    reshape(
      id,
      event.shiftKey
        ? sizedTo(
            shape,
            { width: width + across, height: height + down },
            picture,
          )
        : movedTo(shape, { left: left + across, top: top + down }, picture),
    );
  };

  const refused = faults.at(place("picture")).errorMessage;
  const pictureRule = isUnread ? words.rules.pictureFile : refused;
  const placesRule = faults.at(place("places")).errorMessage;
  const marksRule = faults.at(place("places-right")).errorMessage;
  const adds = (kind: DrawnKind, label: string) => ({
    label,
    onPress: () => {
      add(newShape(kind, picture));
    },
  });
  /** A field of the place shown, which puts it where `shapeOf` says. */
  const field = (
    { id, shape }: DraftPlace,
    side: keyof Box,
    shapeOf: (pixels: number) => Shape,
  ) => (
    <PercentField
      key={`${id} ${side}`}
      label={onPicture[side]}
      percent={percentsOf(shape)[side]}
      onEnter={(percent) => {
        const whole =
          side === "left" || side === "width" ? picture.width : picture.height;
        change(id, { shape: shapeOf((percent * whole) / 100) });
      }}
      onLeave={() => {
        say(places.findIndex((one) => one.id === id) + 1, shape);
      }}
    />
  );

  return (
    <>
      <div className="provatia-field">
        <span id={ids.control} className="provatia-field-label">
          {onPicture.picture}
        </span>
        {address === undefined ? null : (
          <>
            <div
              ref={frame}
              className="staff-picture"
              role="application"
              aria-labelledby={ids.control}
              aria-describedby={ids.description}
              onPointerDown={onPointerDown}
              onPointerMove={onPointerMove}
              onPointerUp={onPointerUp}
              onLostPointerCapture={letGo}
            >
              <img
                src={address}
                alt={picture.description}
                draggable={false}
                {...(isMeasured
                  ? { width: picture.width, height: picture.height }
                  : {})}
                onLoad={({ currentTarget }) => {
                  setIsUnread(false);
                  if (!isMeasured) {
                    // React draws a load later than typing, and what is
                    // typed until then would take the size back.
                    flushSync(() => {
                      onChange(
                        measured(picture, {
                          width: currentTarget.naturalWidth,
                          height: currentTarget.naturalHeight,
                        }),
                      );
                    });
                  }
                }}
                onError={() => {
                  setIsUnread(true);
                }}
              />
              <svg>
                {isMeasured
                  ? places.map((one, index) => {
                      const shape =
                        changing?.id === one.id ? changing.shape : one.shape;
                      const isShown = one.id === shown?.id;
                      const drawn = { box: boxOf(shape), picture };
                      return (
                        <g
                          key={one.id}
                          id={markOf(one.id)}
                          className="staff-picture-place"
                          role="button"
                          tabIndex={0}
                          aria-label={onPicture.placeCalled(
                            index + 1,
                            one.name.trim(),
                          )}
                          aria-current={isShown ? true : undefined}
                          onFocus={() => {
                            setSelected(one.id);
                          }}
                          onKeyDown={(event) => {
                            onKeyDown(event, one);
                          }}
                        >
                          <DrawnShape shape={shape} picture={picture} />
                          <PlaceNumber {...drawn} number={index + 1} />
                          {isShown && shape.shape !== "outline" ? (
                            <SizeHandle {...drawn} />
                          ) : null}
                        </g>
                      );
                    })
                  : null}
                {changing !== undefined && changing.id === undefined ? (
                  <DrawnShape shape={changing.shape} picture={picture} />
                ) : null}
              </svg>
            </div>
            <div
              id={place("places")}
              className="staff-picture-adding"
              data-invalid={placesRule === undefined ? undefined : true}
            >
              <span id={ids.description} className="provatia-field-description">
                {onPicture.hint}
              </span>
              <div ref={adding} className="provatia-row-actions">
                <AddButtons
                  full={isFull ? words.atMost(MAX_PLACES) : undefined}
                  variant="secondary"
                  isDisabled={!isMeasured}
                  buttons={[
                    adds("rectangle", onPicture.addRectangle),
                    adds("circle", onPicture.addCircle),
                  ]}
                />
              </div>
            </div>
            <FieldNotes
              ids={ids}
              description={undefined}
              errorMessage={placesRule}
            />
          </>
        )}
        <span role="status" className="provatia-visually-hidden">
          {said}
        </span>
        <div id={place("picture")}>
          <FileField
            label={file === undefined ? onPicture.choose : onPicture.another}
            emptyText={
              places.length === 0 ? onPicture.taken : onPicture.placesStay
            }
            acceptedFileTypes={PICTURES}
            isDisabled={isPending}
            onSelect={(chosen) => {
              // The operation shows a refusal, and never rejects.
              void store(chosen, take);
            }}
            {...(pictureRule === undefined
              ? {}
              : { errorMessage: pictureRule })}
          />
        </div>
        {isPending ? <Notice>{storing}</Notice> : null}
        <RefusalNotice
          refusal={refusal}
          rules={{ "/file": words.rules.pictureFile }}
          isAlone
        />
      </div>
      {file === undefined ? null : (
        <div id={place("picture-shows")}>
          <TextField
            label={describe(1, 1)}
            description={describePurpose}
            lang={language}
            dir={directionOf(language)}
            value={picture.description}
            onChange={(shows) => {
              onChange({ ...picture, description: shows });
            }}
            {...faults.at(place("picture-shows"))}
          />
        </div>
      )}
      {children}
      {places.length === 0 ? null : (
        <div className="provatia-field">
          <span id={listIds.control} className="provatia-field-label">
            {onPicture.places}
          </span>
          <span id={listIds.description} className="provatia-field-description">
            {description}
          </span>
          <div
            id={place("places-right")}
            className="staff-question-lines"
            role={isOne ? "radiogroup" : "group"}
            aria-labelledby={listIds.control}
            aria-describedby={describedBy(listIds, description, marksRule)}
            aria-invalid={isOne && marksRule !== undefined ? true : undefined}
          >
            {places.map((one, index) => (
              <div
                key={one.id}
                className="staff-picture-row"
                data-shown={one.id === shown?.id ? true : undefined}
                onFocus={() => {
                  setSelected(one.id);
                }}
              >
                {before?.(one, index + 1)}
                <span className="staff-picture-row-number" aria-hidden="true">
                  {index + 1}
                </span>
                <div id={place(`place-${one.id}-name`)}>
                  <TextField
                    label={onPicture.nameOf(index + 1)}
                    isLabelHidden
                    lang={language}
                    dir={directionOf(language)}
                    autoComplete="off"
                    value={one.name}
                    onChange={(name) => {
                      change(one.id, { name });
                    }}
                    {...faults.at(place(`place-${one.id}-name`))}
                  />
                </div>
                <Button
                  variant="text"
                  label={onPicture.removePlace(index + 1)}
                  onPress={() => {
                    removeOne(() => {
                      onChange(withoutPlace(picture, one.id));
                    });
                  }}
                >
                  {words.remove}
                </Button>
                {after?.(one, index + 1)}
              </div>
            ))}
          </div>
          <FieldNotes
            ids={listIds}
            description={undefined}
            errorMessage={marksRule}
          />
        </div>
      )}
      {shown === undefined || !isMeasured ? null : (
        <fieldset className="staff-picture-position">
          <legend className="provatia-field-label">
            {onPicture.positionOf(places.indexOf(shown) + 1)}
          </legend>
          <div>
            {field(shown, "left", (left) =>
              movedTo(shown.shape, { ...boxOf(shown.shape), left }, picture),
            )}
            {field(shown, "top", (top) =>
              movedTo(shown.shape, { ...boxOf(shown.shape), top }, picture),
            )}
            {shown.shape.shape === "outline"
              ? null
              : field(shown, "width", (width) =>
                  sizedTo(shown.shape, { width }, picture),
                )}
            {shown.shape.shape === "rectangle"
              ? field(shown, "height", (height) =>
                  sizedTo(shown.shape, { height }, picture),
                )
              : null}
          </div>
        </fieldset>
      )}
    </>
  );
}
