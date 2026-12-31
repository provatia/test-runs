/**
 * The examinations that have responses the marker can mark, and below them
 * those that have none left and marks of theirs that they may still change:
 * the first screen of one who does nothing else, which follows the responses
 * candidates hand in while it is shown (`specs/platform/staff-interface/examinations`
 * "What needs someone now stands first").
 */
import type {
  ExaminationMarked,
  ExaminationToMark,
} from "@provatia/platform-client";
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

/** The examinations that have nothing left but marks to change, if any. */
function Marked(): ReactNode {
  const words = examinationsStrings.useStrings().marking.marksGiven;
  const pages = usePages<ExaminationMarked>("/v1/examinations-marked", {
    isAside: true,
    followedAfter: FOLLOWED_AFTER_MILLISECONDS,
  });
  if (pages.refusal === undefined && !pages.hasOthers && !pages.rows?.length) {
    return null;
  }
  return (
    <section className="staff-section">
      <h2>{words.title}</h2>
      <p>{words.explanation}</p>
      <Listing<ExaminationMarked>
        label={words.title}
        pages={pages}
        rowKey={({ id }) => id}
        emptyText=""
      >
        {({ id, title }) => (
          <Row
            title={<Link to={`/examinations/${id}/marking`}>{title}</Link>}
          />
        )}
      </Listing>
    </section>
  );
}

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
      <Marked />
    </Page>
  );
}
