/**
 * The questions saved without something their document had, which a candidate
 * reads as whole: each stays in a list until it was opened or put aside, also
 * after the browser was closed.
 */
import { directionOf } from "@provatia/player-components/direction";
import type { ReactNode } from "react";

import { Button, Row } from "../../../../components/index.ts";
import type { useDrafts } from "../../../../forms/draft-store.tsx";
import { focusHeading } from "../../../../heading.ts";
import { questionStrings } from "../../../../locales/part-strings.ts";
import { Link } from "../../../../navigation/routing.tsx";
import { LeftOutNote } from "./found.tsx";
import type { LeftOut } from "./reading/marks.ts";

/** A question that was saved without something its document had. */
interface Loss {
  readonly item: string;
  readonly language: string;
  readonly text: string;
  readonly leftOut: readonly LeftOut[];
}

/** What holds them. */
type Drafts = ReturnType<typeof useDrafts>;

/** The key they are kept under. */
const KEY = "pasted losses";

/** Those that `drafts` holds. */
export function lossesIn(drafts: Drafts): readonly Loss[] {
  return (drafts.read(KEY) as readonly Loss[] | undefined) ?? [];
}

/** Takes the question of `item` out of those `drafts` holds. */
export function endLoss(drafts: Drafts, item: string): void {
  const others = lossesIn(drafts).filter((loss) => loss.item !== item);
  if (others.length === 0) {
    drafts.discard(KEY);
  } else {
    drafts.keep(KEY, others);
  }
}

/** Has `drafts` hold `loss`, in the place of an earlier one of its question. */
export function keepLoss(drafts: Drafts, loss: Loss): void {
  endLoss(drafts, loss.item);
  drafts.keep(KEY, [...lossesIn(drafts), loss]);
}

/** The list of them. */
export function Losses({
  losses,
  onEnd,
}: {
  readonly losses: readonly Loss[];
  /** Takes the question of `item` out of the list. */
  readonly onEnd: (item: string) => void;
}): ReactNode {
  const { paste: words } = questionStrings.useStrings();
  return losses.length === 0 ? null : (
    <section className="staff-section">
      <h2>{words.losses}</h2>
      <p>{words.lossesPurpose}</p>
      <ul className="provatia-rows">
        {losses.map(({ item, language, text, leftOut }) => (
          <Row
            key={item}
            title={
              <Link
                to={`/item-bank/${item}/revision`}
                onFollow={() => onEnd(item)}
              >
                <span lang={language} dir={directionOf(language)}>
                  {text}
                </span>
              </Link>
            }
            actions={
              <Button
                variant="text"
                label={words.putAsideOf(text)}
                onPress={() => {
                  onEnd(item);
                  // The button that had the focus goes with its row.
                  focusHeading();
                }}
              >
                {words.putAside}
              </Button>
            }
          >
            <LeftOutNote leftOut={leftOut} />
          </Row>
        ))}
      </ul>
    </section>
  );
}
