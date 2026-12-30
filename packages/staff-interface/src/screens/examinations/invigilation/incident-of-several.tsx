/**
 * Recording what happened to everybody in a room, or in the examination, as a
 * power cut or a fire alarm: once for all of them, and not at each.
 */
import type { ExaminationInFull } from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { byName } from "../../../language/by-name.ts";
import { useLanguage } from "../../../locales/localization.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate, useQuery } from "../../../navigation/routing.tsx";
import { filled } from "../rooms/rooms.ts";
import { IncidentForm } from "./incident-form.tsx";

/**
 * An incident of a room of the examination `id`, at first the one that the
 * address names, or of the whole of it.
 */
export function IncidentOfSeveral({ id }: { readonly id: string }): ReactNode {
  const {
    incidents: words,
    invigilation,
    moves,
  } = examinationsStrings.useStrings();
  const language = useLanguage();
  const navigate = useNavigate();
  const { value: examination, refusal } = useLoaded<ExaminationInFull>(
    `/v1/examinations/${id}`,
  );
  const [chosen, setChosen] = useState(useQuery().get("room") ?? "");
  const parent = {
    to: `/examinations/${id}/invigilation`,
    title: invigilation.title,
  };
  if (examination === undefined) {
    return (
      <UnreadPage
        title={words.recordHeading}
        parent={parent}
        refusal={refusal}
      />
    );
  }
  const isOfRooms = !examination.covers_every_entry;
  const rooms = byName(filled(examination), ({ name }) => name, language).map(
    ({ name }) => ({ value: name, label: name }),
  );
  if (isOfRooms && rooms.length === 0) {
    return (
      <Page title={words.recordHeading} parent={parent}>
        <p>{invigilation.askForRoom}</p>
      </Page>
    );
  }
  const none = {
    value: "",
    label: isOfRooms ? moves.chooseRoom : words.wholeExamination,
  };
  const choices = isOfRooms && rooms.length === 1 ? rooms : [none, ...rooms];
  const [first = none] = choices;
  const { value: room } =
    choices.find(({ value }) => value === chosen) ?? first;
  return (
    <Page
      title={words.recordHeading}
      parent={parent}
      {...(choices.length > 1 ? {} : { lead: <p>{first.label}</p> })}
    >
      <IncidentForm
        path={`/v1/examinations/${id}`}
        several={{ room, choices, onChoose: setChosen, isOfRooms }}
        onRecorded={() => {
          navigate(parent.to);
        }}
      />
    </Page>
  );
}
