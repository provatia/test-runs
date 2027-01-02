/** Whether `media` failed to load, and plays only once it is loaded again. */
export function hasFailed(media: HTMLMediaElement): boolean {
  return (
    media.error !== null ||
    media.networkState === HTMLMediaElement.NETWORK_NO_SOURCE
  );
}

/**
 * Has `listener` hear, until `signal` aborts, each time `media` fails to load.
 * Media that names its files by `source` fails with the last of them, whose
 * event does not bubble.
 */
export function onUnloaded(
  media: HTMLMediaElement,
  listener: () => void,
  signal?: AbortSignal,
): void {
  media.addEventListener(
    "error",
    ({ target }) => {
      const sources = media.querySelectorAll("source");
      if (target === media || target === sources[sources.length - 1]) {
        listener();
      }
    },
    { capture: true, ...(signal === undefined ? {} : { signal }) },
  );
}

/**
 * How far from its place media may be found, in seconds, as a browser goes on
 * from what has been heard, a tenth of a second behind.
 */
const PLACE_SECONDS = 0.5;

/**
 * Has `media` go on from the place that it has reached, wherever it is moved
 * to by the controls that a phone and a browser put over what plays, which no
 * page can take away: they would have it heard again without a play that
 * counts. Returns what lets it be played from its start.
 */
export function keepPlace(media: HTMLMediaElement): () => void {
  let reached = 0;
  media.addEventListener("timeupdate", () => {
    if (!media.seeking) {
      reached = Math.max(reached, media.currentTime);
    }
  });
  media.addEventListener("seeking", () => {
    if (Math.abs(media.currentTime - reached) > PLACE_SECONDS) {
      media.currentTime = reached;
    }
  });
  return () => {
    reached = 0;
  };
}

/**
 * The recording interactions of the question that `element`, media of its
 * content or of its stimulus, stands at, which record once it has been heard.
 */
export function recordingsAfter(
  element: Element,
): readonly HTMLElementTagNameMap["provatia-recording-interaction"][] {
  const root = element.getRootNode() as Document | ShadowRoot;
  const item = root instanceof ShadowRoot ? root.host.getRootNode() : root;
  return [
    ...((item as ParentNode)
      .querySelector('[part="body"]')
      ?.shadowRoot?.querySelectorAll("provatia-recording-interaction") ?? []),
  ];
}

/**
 * Settles once the browser has answered for the microphone of each of
 * {@link recordingsAfter} `element`; `undefined` where there is none. A phone
 * lays its own question over the page, and a recording that is heard once would
 * play under it.
 */
export function microphoneAnswered(
  element: Element,
): Promise<unknown> | undefined {
  const recordings = recordingsAfter(element);
  return recordings.length === 0
    ? undefined
    : Promise.all(
        recordings.map(async (recording) => {
          await customElements.whenDefined(recording.localName);
          await recording.answered;
        }),
      );
}

/**
 * Whether `error`, with which a play was rejected, says that the browser
 * starts no media that no person started.
 */
export function isRefusal(error: unknown): boolean {
  return error instanceof DOMException && error.name === "NotAllowedError";
}

/** Loads `media` anew, at the place it has reached. */
export function loadAnew(media: HTMLMediaElement): void {
  const reached = media.currentTime;
  // Media that has begun would start by itself again.
  media.autoplay &&= reached === 0;
  media.load();
  media.currentTime = reached;
}

/**
 * Plays `media` from where it stands, loading it again first where it failed
 * to; rejects as `HTMLMediaElement.play` does.
 */
export async function playMedia(media: HTMLMediaElement): Promise<void> {
  if (hasFailed(media)) {
    loadAnew(media);
  }
  await media.play();
}
