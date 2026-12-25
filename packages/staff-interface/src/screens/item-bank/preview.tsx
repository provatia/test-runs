/**
 * The preview of a version of an item or of a test, or of a question that is
 * not saved, in the player, as a candidate would take it: a preview attempt
 * starts as the screen opens, and ends as it is left or as another starts in
 * its place. A preview the kernel refuses for what it was not given, such as
 * the credentials of a CAT engine, asks for it.
 */
import type {
  ContentDescription,
  PreviewAccess,
} from "@provatia/platform-client";
import {
  AttemptCompletedEvent,
  AttemptLoadedEvent,
  PlayerFailedEvent,
} from "@provatia/player";
import {
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";

import { request } from "../../api/api.ts";
import { useLoaded } from "../../api/loading.ts";
import { useOperation } from "../../api/operation.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import {
  Button,
  focusHeading,
  headingAfter,
  Notice,
} from "../../components/index.ts";
import {
  type AttemptContext,
  contextFaults,
  ContextFields,
  contextMembers,
  contextRules,
  NO_CONTEXT,
} from "../../forms/attempt-context.tsx";
import {
  type CatEngine,
  CatEngineFields,
  engineMembers,
  engineRules,
} from "../../forms/cat-engines.tsx";
import { useDrafts } from "../../forms/draft-store.tsx";
import { Form } from "../../forms/form.tsx";
import { useElementLocale } from "../../language/element-locale.ts";
import { itemBankStrings } from "../../locales/item-bank/strings.ts";
import { useStrings } from "../../locales/localization.tsx";
import { questionStrings } from "../../locales/question/strings.ts";
import { Page, UnreadPage } from "../../navigation/page.tsx";
import { useQuery } from "../../navigation/routing.tsx";
import {
  changeKey,
  type Draft,
  newQuestionAt,
  requestOf,
} from "./question/draft.ts";

/** What a preview is given besides its content. */
interface PreviewOptions {
  readonly context: AttemptContext;
  readonly engines: readonly CatEngine[];
}

/** A preview given nothing but its content. */
const NO_OPTIONS: PreviewOptions = { context: NO_CONTEXT, engines: [] };

/** Ends the preview `id`. */
function end(id: string): void {
  // A preview whose end is refused or not answered is removed by the
  // assessment platform within 24 hours, so nothing is lost.
  void request("POST", `/v1/previews/${id}/end`);
}

/** The player of the attempt `access` gives; `onCompleted` once it ends. */
function Player({
  access,
  onCompleted,
}: {
  readonly access: PreviewAccess;
  readonly onCompleted: () => void;
}): ReactNode {
  const strings = useStrings();
  const locale = useElementLocale();
  const host = useRef<HTMLDivElement>(null);
  const [player] = useState(() => document.createElement("provatia-player"));
  const [isUnread, setIsUnread] = useState(false);

  useEffect(() => {
    player.setAttribute("base-url", access.kernel_url);
    player.setAttribute("token", access.candidate_session_token);
    host.current?.replaceChildren(player);
    return () => {
      player.remove();
    };
  }, [player, access]);
  useEffect(() => {
    player.locale = locale;
  }, [player, locale]);
  useEffect(() => {
    let isLoaded = false;
    const loaded = () => {
      isLoaded = true;
      setIsUnread(false);
    };
    // The player tells the candidate of a failure once it shows the
    // attempt; one that kept it from showing any is the screen's to tell.
    const failed = () => {
      setIsUnread(!isLoaded);
    };
    player.addEventListener(AttemptLoadedEvent.type, loaded);
    player.addEventListener(PlayerFailedEvent.type, failed);
    player.addEventListener(AttemptCompletedEvent.type, onCompleted);
    return () => {
      player.removeEventListener(AttemptLoadedEvent.type, loaded);
      player.removeEventListener(PlayerFailedEvent.type, failed);
      player.removeEventListener(AttemptCompletedEvent.type, onCompleted);
    };
  }, [player, onCompleted]);

  return (
    <>
      {isUnread ? (
        <Notice tone="error">{strings.problems.kernel_unavailable}</Notice>
      ) : null}
      <div ref={host} className="staff-player" />
    </>
  );
}

/** Where a preview is. */
type Stage = "starting" | "taken" | "completed" | "refused" | "options";

/** What a preview shows, as its request names it. */
type Previewed =
  | { readonly item: string; readonly version: number }
  | { readonly test: string; readonly test_version: number }
  | { readonly question: object };

/** The preview of `content`, which starts as it is shown. */
export function Preview({
  content,
}: {
  readonly content: Previewed;
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  const starting = useOperation();
  const [options, setOptions] = useState(NO_OPTIONS);
  const [stage, setStage] = useState<Stage>("starting");
  const [access, setAccess] = useState<PreviewAccess>();
  const isOpen = useRef(false);
  // A question written here reads no context, and no CAT engine chooses it.
  const isQuestion = "question" in content;
  const rules = {
    ...contextRules(options.context, strings),
    ...engineRules(options.engines, strings),
  };

  /** Starts a preview, and resolves with whether it asks for its options. */
  const start = async (given: PreviewOptions): Promise<boolean> => {
    setStage("starting");
    setAccess(undefined);
    const started = await starting.answerTo<PreviewAccess>(
      "POST",
      "/v1/previews",
      {
        body: {
          ...content,
          ...contextMembers(given.context),
          ...engineMembers(given.engines),
        },
      },
    );
    if (started?.ok !== true) {
      // Another refusal than of what was given, or was not, is mended by none
      // of the options, which stay in sight of whoever entered any.
      const isOfOptions = started?.status === 422 || given !== NO_OPTIONS;
      setStage(isOfOptions ? "options" : "refused");
      return isOfOptions;
    }
    if (isOpen.current) {
      setAccess(started.value);
      setStage("taken");
    } else {
      end(started.value.id);
    }
    return false;
  };
  const startAgain = async () => {
    const focusAfter = headingAfter();
    if (await start(options)) {
      // The form of the options takes the place of the button pressed.
      focusAfter();
    }
  };

  const open = useRef(start);
  useEffect(() => {
    isOpen.current = true;
    // The operation shows a refusal, and never rejects.
    void open.current(NO_OPTIONS);
    return () => {
      isOpen.current = false;
    };
  }, []);
  // The preview shown ends with the screen, and before another takes its
  // place.
  useEffect(
    () =>
      access === undefined
        ? undefined
        : () => {
            end(access.id);
          },
    [access],
  );
  const complete = useCallback(() => {
    setStage("completed");
  }, []);

  return (
    <>
      {stage === "starting" ? <Notice>{words.previewStarting}</Notice> : null}
      {stage === "completed" ? <Notice>{words.previewCompleted}</Notice> : null}
      {stage === "options" && !isQuestion ? (
        <Form
          operation={starting}
          rules={rules}
          layout="section"
          onSubmit={() => {
            const faults = contextFaults(options.context);
            if (faults.length > 0) {
              starting.refuse(...faults);
              return;
            }
            // The operation shows a refusal, and never rejects.
            void start(options);
            focusHeading();
          }}
        >
          <ContextFields
            hasEnvironment
            context={options.context}
            rules={rules}
            refusal={starting.refusal}
            onChange={(context) => {
              setOptions({ ...options, context });
            }}
          />
          {/* The one item of an item's preview is chosen by no engine. */}
          {"test" in content ? (
            <CatEngineFields
              engines={options.engines}
              rules={rules}
              refusal={starting.refusal}
              onChange={(engines) => {
                setOptions({ ...options, engines });
              }}
            />
          ) : null}
          <Button variant="primary" type="submit">
            {words.previewStart}
          </Button>
        </Form>
      ) : (
        <>
          <RefusalNotice refusal={starting.refusal} />
          <div className="staff-actions">
            <Button
              onPress={() => {
                if (!starting.isPending) {
                  // The operation shows a refusal, and never rejects.
                  void startAgain();
                }
              }}
            >
              {words.previewAgain}
            </Button>
            {isQuestion ? null : (
              <Button
                onPress={() => {
                  if (!starting.isPending) {
                    setAccess(undefined);
                    setStage("options");
                    focusHeading();
                  }
                }}
              >
                {words.previewOptions}
              </Button>
            )}
          </div>
        </>
      )}
      {access === undefined ? null : (
        <Player key={access.id} access={access} onCompleted={complete} />
      )}
    </>
  );
}

/** The screen of the preview of version `version` of `id`. */
export function PreviewScreen({
  id,
  version,
}: {
  readonly id: string;
  readonly version: number;
}): ReactNode {
  const strings = useStrings();
  const { itemBank: words } = itemBankStrings.useStrings();
  const description = useLoaded<ContentDescription>(
    `/v1/content/${id}/versions/${String(version)}/description`,
  );
  const title = description.value?.title;
  if (title === undefined) {
    return (
      <UnreadPage
        title={words.preview}
        parent={{ to: "/item-bank", title: strings.areas.itemBank }}
        refusal={description.refusal}
      />
    );
  }
  return (
    <Page
      title={words.previewTitle(title)}
      parent={{ to: `/item-bank/${id}/versions/${String(version)}`, title }}
      lead={<p>{words.previewPurpose}</p>}
    >
      <Preview
        content={
          id.startsWith("tst_")
            ? { test: id, test_version: version }
            : { item: id, version }
        }
      />
    </Page>
  );
}

/** The preview of the question written under `draftKey` on the screen `from`. */
function WrittenPreview({
  draftKey,
  from,
}: {
  readonly draftKey: string;
  readonly from: string;
}): ReactNode {
  const words = questionStrings.useStrings();
  const drafts = useDrafts();
  const [question] = useState(() => {
    const draft = drafts.read(draftKey) as Draft | undefined;
    const request = draft && requestOf(draft);
    return request && { item: draft.changes?.item, ...request };
  });
  return (
    <Page
      title={words.preview}
      parent={{ to: `${from}#preview`, title: words.back }}
      lead={
        <p>{question === undefined ? words.notWhole : words.previewPurpose}</p>
      }
    >
      {question === undefined ? null : <Preview content={{ question }} />}
    </Page>
  );
}

/** The screen of the preview of the new question the author is writing. */
export function QuestionPreviewScreen(): ReactNode {
  const { draftKey, path } = newQuestionAt(useQuery());
  return <WrittenPreview draftKey={draftKey} from={path} />;
}

/** The screen of the preview of the change of the question `id`. */
export function ChangePreviewScreen({
  id,
}: {
  readonly id: string;
}): ReactNode {
  return (
    <WrittenPreview
      draftKey={changeKey(id)}
      from={`/item-bank/${id}/revision`}
    />
  );
}
