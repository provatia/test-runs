/** The platform credentials issued, each a link to its screen. */
import type { PlatformCredential } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { usePages } from "../../../api/lists.ts";
import { Row } from "../../../components/index.ts";
import { Listing } from "../../../lists/listing.tsx";
import type { Language } from "../../../locales/locale.ts";
import { useLanguage, useStrings } from "../../../locales/localization.tsx";
import {
  type SettingsStrings,
  settingsStrings,
} from "../../../locales/part-strings.ts";
import { Page } from "../../../navigation/page.tsx";
import { ActionLink, Link } from "../../../navigation/routing.tsx";
import { currentTime } from "../../../time/current.ts";
import { shownEnd, shownMoment } from "../../../time/shown.ts";

/** Whether `credential` is valid, and until or since when. */
export function credentialState(
  credential: PlatformCredential,
  strings: SettingsStrings,
  language: Language,
): string {
  const { revoked_at: revoked, expires_at: expires } = credential;
  if (revoked !== null) {
    return strings.platformCredentials.revoked(shownMoment(revoked, language));
  }
  if (expires === null) {
    return strings.platformCredentials.valid;
  }
  return Date.parse(expires) <= currentTime()
    ? strings.platformCredentials.expired(shownMoment(expires, language))
    : strings.platformCredentials.validUntil(shownEnd(expires, language));
}

export function PlatformCredentials(): ReactNode {
  const strings = useStrings();
  const areaStrings = settingsStrings.useStrings();
  const language = useLanguage();
  const credentials = usePages<PlatformCredential>("/v1/platform-credentials");
  const { title } = areaStrings.platformCredentials;
  return (
    <Page
      title={title}
      parent={{ to: "/settings", title: strings.areas.settings }}
      lead={<p>{areaStrings.platformCredentials.purpose}</p>}
      actions={
        <ActionLink to="/settings/platform-credentials/new" variant="primary">
          {areaStrings.platformCredentials.issue}
        </ActionLink>
      }
    >
      <Listing<PlatformCredential>
        label={title}
        pages={credentials}
        rowKey={({ id }) => id}
        emptyText={areaStrings.platformCredentials.none}
      >
        {(credential) => (
          <Row
            title={
              <Link to={`/settings/platform-credentials/${credential.id}`}>
                {credential.name}
              </Link>
            }
            value={credentialState(credential, areaStrings, language)}
          >
            <code>{credential.scopes.join(", ")}</code>
          </Row>
        )}
      </Listing>
    </Page>
  );
}
