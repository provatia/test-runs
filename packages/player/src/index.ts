/**
 * The complete Provatia player, `<provatia-player>`, assembled from the
 * public components of `@provatia/player-components` and the controller of
 * `@provatia/attempt-controller`. Importing the package defines it and the
 * components. It exports everything those two packages export, so that a
 * page that loads the bundle alone, with no build of its own, reaches each
 * depth of customisation from `provatia-player.js`.
 *
 * @packageDocumentation
 */
export * from "@provatia/player-components";
export * from "@provatia/attempt-controller";
export {
  AttemptCompletedEvent,
  AttemptLoadedEvent,
  PlayerFailedEvent,
  PositionChangedEvent,
  ToolAnnouncedEvent,
  ToolRenewedEvent,
  ToolWithdrawnEvent,
} from "./events.js";
export { forgetFlagsAndSupports } from "./kept.js";
export { ProvatiaPlayer } from "./player.js";
