/** Whether `media` failed to load, and plays only once it is loaded again. */
export function hasFailed(media: HTMLMediaElement): boolean {
  return (
    media.error !== null ||
    media.networkState === HTMLMediaElement.NETWORK_NO_SOURCE
  );
}

/**
 * Plays `media` from where it stands, loading it again first where it failed
 * to; rejects as `HTMLMediaElement.play` does.
 */
export async function playMedia(media: HTMLMediaElement): Promise<void> {
  if (hasFailed(media)) {
    const reached = media.currentTime;
    media.load();
    media.currentTime = reached;
  }
  await media.play();
}
