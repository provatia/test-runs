/**
 * The download of the score reports of an examination, or of those of one of
 * its rooms, in one file to print.
 */
import type { ExaminationInFull } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { Select } from "../../../components/index.ts";
import { FileButton } from "../../../forms/file-button.tsx";
import { byName } from "../../../language/by-name.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { localTimeZone } from "@provatia/player-components/time-zone";
import { filled } from "../rooms/rooms.ts";

/** The choice of the room, where there are several, and the button. */
export function ReportsDownload({
  examination,
}: {
  readonly examination: ExaminationInFull;
}): ReactNode {
  const { results: words, invigilation } = examinationsStrings.useStrings();
  const language = useLanguage();
  const [room, setRoom] = useState("");
  const rooms = byName(filled(examination), ({ name }) => name, language);
  const ofRoom = room === "" ? {} : { room };
  return (
    <>
      {rooms.length > 1 ? (
        <Select
          label={words.reportsOf}
          options={[
            { value: "", label: invigilation.everyRoom },
            ...rooms.map(({ name }) => ({ value: name, label: name })),
          ]}
          value={room}
          onChange={setRoom}
        />
      ) : null}
      <FileButton
        label={words.downloadReports}
        variant="text"
        path={`/v1/examinations/${examination.id}/results/reports`}
        body={{ language, time_zone: localTimeZone(), ...ofRoom }}
        name={`${`${words.reportsFile} ${examination.title} ${room}`.trim()}.pdf`}
        rules={{
          reports_off: words.reportsOff,
          too_many_reports: words.tooManyReports,
        }}
      />
      <p className="provatia-field-description">{words.reportsPurpose}</p>
    </>
  );
}
