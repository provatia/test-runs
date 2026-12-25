/**
 * Rescoring an examination with a version of an item, such as one whose
 * answer key is corrected: the item is found in the item bank, and then its
 * version chosen.
 */
import type {
  ListedContent,
  RescoredExamination,
} from "@provatia/platform-client";
import { type ReactNode, useState } from "react";

import { useLoaded } from "../../../api/loading.ts";
import { useOperation } from "../../../api/operation.ts";
import { errorAt } from "../../../api/refusal.tsx";
import { Button, focusHeading, Select } from "../../../components/index.ts";
import { Form } from "../../../forms/form.tsx";
import { ItemSearch } from "../../../lists/item-search.tsx";
import { examinationsStrings } from "../../../locales/examinations/strings.ts";
import { useStrings } from "../../../locales/localization.tsx";
import { Page, UnreadPage } from "../../../navigation/page.tsx";
import { useNavigate, useQuery } from "../../../navigation/routing.tsx";

/** The form that rescores the examination `id` with a version of `item`. */
function RescoringForm({
  id,
  item,
  onOther,
}: {
  readonly id: string;
  readonly item: ListedContent;
  /** Goes back to the choice of an item. */
  readonly onOther: () => void;
}): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().results;
  const rescoring = useOperation();
  const navigate = useNavigate();
  const [version, setVersion] = useState(item.version);
  const { rescoringRules: rules } = words;
  const rescore = async () => {
    const rescored = await rescoring.send<RescoredExamination>(
      "POST",
      `/v1/examinations/${id}/rescoring`,
      { body: { item: item.id, version } },
    );
    if (rescored !== undefined) {
      navigate(`/examinations/${id}/results`);
    }
  };
  return (
    <Form
      operation={rescoring}
      rules={rules}
      onSubmit={() => {
        // The operation shows a refusal, and never rejects.
        void rescore();
      }}
    >
      <p>{words.rescoredItem(item.title)}</p>
      <Select<string>
        label={words.rescoredVersion}
        value={String(version)}
        options={Array.from({ length: item.version }, (_, index) => ({
          value: String(item.version - index),
          label:
            index === 0
              ? strings.content.latestVersion(item.version)
              : String(item.version - index),
        }))}
        onChange={(chosen) => {
          setVersion(Number(chosen));
        }}
        {...errorAt(rescoring.refusal, rules, "/version")}
        {...errorAt(rescoring.refusal, rules, "/item")}
      />
      <div className="staff-actions">
        <Button variant="primary" type="submit">
          {words.startRescoring}
        </Button>
        <Button onPress={onOther}>{words.otherItem}</Button>
      </div>
    </Form>
  );
}

/** The screen that rescores the examination `id`. */
export function Rescoring({ id }: { readonly id: string }): ReactNode {
  const strings = useStrings();
  const words = examinationsStrings.useStrings().results;
  const loaded = useLoaded<RescoredExamination>(`/v1/examinations/${id}`);
  // The page of a question that was corrected names it.
  const named = useQuery().get("item");
  const corrected = useLoaded<ListedContent>(
    named === null ? undefined : `/v1/content/${named}`,
    { isAside: true },
  );
  const [chosen, setChosen] = useState<ListedContent | null>();
  const item = chosen === undefined ? corrected.value : (chosen ?? undefined);
  const parent = {
    to: `/examinations/${id}/results`,
    title: loaded.value?.title ?? words.title,
  };
  if (loaded.value === undefined) {
    return (
      <UnreadPage
        title={words.rescore}
        parent={parent}
        refusal={loaded.refusal}
      />
    );
  }
  const choose = (found: ListedContent | null) => {
    setChosen(found);
    // The control pressed goes with the step it belongs to.
    focusHeading();
  };
  return (
    <Page title={words.rescore} parent={parent}>
      <p>{words.rescoreExplanation}</p>
      {item === undefined ? (
        <section className="staff-section">
          <h2>{words.chooseItem}</h2>
          <ItemSearch
            actionsOf={(found) => (
              <Button
                label={strings.content.chooseItem(found.title)}
                onPress={() => {
                  choose(found);
                }}
              >
                {strings.content.choose}
              </Button>
            )}
          />
        </section>
      ) : (
        <RescoringForm
          id={id}
          item={item}
          onOther={() => {
            choose(null);
          }}
        />
      )}
    </Page>
  );
}
