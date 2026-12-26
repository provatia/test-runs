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
