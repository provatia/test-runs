/**
 * Whether the organisation holds its candidates' photos, and for how long:
 * an administrator turns them on with a retention, which leads to the page
 * that stores some, changes it, or turns them off, which erases every photo
 * once confirmed
 * (`specs/platform/candidates` "Photos held by choice").
 */
import type { Me } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { ConfirmedButton } from "../../forms/confirmed-button.tsx";
import { settingsStrings } from "../../locales/part-strings.ts";
import { Link } from "../../navigation/routing.tsx";
import { RetentionScreen } from "./retention-screen.tsx";

/**
 * The settings of photos, as `me` reads them, who is given themselves again
 * by `onMeChanged` once photos are turned on or off.
 */
export function PhotoSettings({
  me,
  onMeChanged,
}: {
  readonly me: Me;
  readonly onMeChanged: (me: Me) => void;
}): ReactNode {
  const words = settingsStrings.useStrings().photos;
  return (
    <RetentionScreen
      member="photo_retention_days"
      words={words}
      lead={({ photo_retention_days: held }) => (
        <>
          <p>{held === null ? words.notHeld : words.held(held)}</p>
          <p>{words.whoSees}</p>
          {held === null ? null : (
            <p>
              <Link to="/candidates/photos">{words.choose}</Link>
            </p>
          )}
        </>
      )}
      turnOff={(onTurnedOff) => (
        <ConfirmedButton
          label={words.turnOff}
          variant="secondary"
          confirmation={{
            title: words.turnOffTitle,
            consequences: words.turnOffConsequences,
          }}
          onConfirm={onTurnedOff}
        />
      )}
      onSaved={({ photo_retention_days: held }) => {
        // Whether photos are held shows on other screens, as what the staff
        // member reads of themselves says it.
        if ((held !== null) !== me.photos_held) {
          onMeChanged({ ...me, photos_held: held !== null });
        }
      }}
    />
  );
}
