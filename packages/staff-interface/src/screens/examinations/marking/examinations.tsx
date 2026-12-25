/**
 * The examinations that have responses the marker can mark, the first screen
 * of one who does nothing else, which follows the responses candidates hand
 * in while it is shown (`specs/platform/staff-interface/examinations` "What
 * needs someone now stands first").
 */
import type { ExaminationToMark } from "@provatia/platform-client";
import type { ReactNode } from "react";

import { usePages } from "../../../api/lists.ts";
import { Button, Row } from "../../../components/index.ts";
import { Listing } from "../../../lists/listing.tsx";
import { examinationsStrings } from "../../../locales/part-strings.ts";
import { Page } from "../../../navigation/page.tsx";
import { Link } from "../../../navigation/routing.tsx";
import { FOLLOWED_AFTER_MILLISECONDS } from "../stage.ts";
import { useStart } from "./taking.ts";

/** An examination, with the button that opens a response of it. */
function ToMark({
  examination: { id, title, responses },
}: {
  readonly examination: ExaminationToMark;
}): ReactNode {
  const { examinations: words } = examinationsStrings.useStrings();
  const { start } = useStart(id);
  return (
    <Row
      title={<Link to={`/examinations/${id}/marking`}>{title}</Link>}
      actions={
        <Button
          label={words.ofExamination(words.mark, title)}
          variant="primary"
          onPress={() => {
            // The screen it leads to shows a refusal, and it never rejects.
            void start();
          }}
        >
          {words.mark}
        </Button>
      }
    >
      {words.toMark(
        responses.awaiting_first_mark +
          responses.awaiting_second_mark +
          responses.awaiting_adjudication,
      )}
    </Row>
  );
}

/** The screen. */
export function ExaminationsToMarkScreen(): ReactNode {
  const words = examinationsStrings.useStrings().marking;
  const pages = usePages<ExaminationToMark>("/v1/examinations-to-mark", {
    followedAfter: FOLLOWED_AFTER_MILLISECONDS,
  });
  return (
    <Page title={words.title}>
      <Listing<ExaminationToMark>
        label={words.title}
        pages={pages}
        rowKey={({ id }) => id}
        emptyText={words.nothingToMark}
      >
        {(examination) => <ToMark examination={examination} />}
      </Listing>
    </Page>
  );
}
