import { isLanguage } from "./languages.js";

/**
 * Shows, in each video of `roots`, the caption track in `language`, the
 * language of the item, or else its first caption track, so that the
 * captions show from the start of playback, as `specs/player/accessibility`
 * "Captions" requires while the `captions` support is on; any other
 * caption or subtitle track showing, as the content's `default` shows one,
 * is hidden, so that one track shows. Returns what undoes it: each track
 * whose mode changed is given back the mode it had once the support is
 * turned off.
 */
export function showCaptions(
  roots: readonly ParentNode[],
  language: string | undefined,
): () => void {
  const changed: [TextTrack, TextTrackMode][] = [];
  for (const video of roots.flatMap((root) => [
    ...root.querySelectorAll("video"),
  ])) {
    const elements = [...video.querySelectorAll("track")];
    const tracks = elements.filter((track) => track.kind === "captions");
    const chosen =
      tracks.find(
        (track) =>
          language !== undefined && isLanguage(track.srclang, language),
      ) ??
      tracks.find(
        // Those of a region, as en-US, serve an item in en.
        (track) =>
          language !== undefined && isLanguage(language, track.srclang),
      ) ??
      tracks[0];
    if (chosen === undefined) {
      continue;
    }
    for (const element of elements) {
      const mode =
        element === chosen
          ? "showing"
          : element.track.mode === "showing" &&
              (element.kind === "captions" || element.kind === "subtitles")
            ? "hidden"
            : element.track.mode;
      if (mode !== element.track.mode) {
        changed.push([element.track, element.track.mode]);
        element.track.mode = mode;
      }
    }
  }
  return () => {
    for (const [track, mode] of changed) {
      track.mode = mode;
    }
  };
}

/**
 * Takes the caption tracks out of each video of `roots`, so that neither the
 * browser's controls nor a media interaction's offer them, as a PNP document
 * that prohibits `captions` asks. Returns what puts each back in its place.
 */
export function withholdCaptions(roots: readonly ParentNode[]): () => void {
  const withheld = roots
    .flatMap((root) => [
      ...root.querySelectorAll<HTMLTrackElement>("video track"),
    ])
    .filter((track) => track.kind === "captions")
    .map((track) => {
      const place = document.createComment("");
      track.replaceWith(place);
      return { track, place };
    });
  return () => {
    for (const { track, place } of withheld) {
      place.replaceWith(track);
    }
  };
}
