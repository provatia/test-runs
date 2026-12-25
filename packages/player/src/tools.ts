import type { Snapshot } from "@provatia/attempt-controller";
import {
  type AnnouncedTool,
  announcedTools,
  type PnpDocument,
  withoutGrants,
} from "@provatia/player-components";

import {
  ToolAnnouncedEvent,
  ToolRenewedEvent,
  ToolWithdrawnEvent,
} from "./events.js";

/**
 * What tells one announced tool from another: its name, the type of a
 * calculator, and the companion materials that declare it, with the grant
 * of each asset URL left out, so that a renewed grant keeps the tool.
 */
function toolKey(tool: AnnouncedTool): string {
  return JSON.stringify([
    tool.name,
    tool.calculatorType,
    tool.materials.map(withoutGrants),
  ]);
}

/** The tools a player has announced to its host, which supplies them. */
export class Tools {
  readonly #player: EventTarget;
  /** The tools announced, each with a slot. */
  #announced: readonly AnnouncedTool[] = [];

  constructor(player: EventTarget) {
    this.#player = player;
  }

  /** The tools announced for the item on screen. */
  get announced(): readonly AnnouncedTool[] {
    return this.#announced;
  }

  /** Withdraws the tools announced, as the attempt they are for is closed. */
  clear(): void {
    const previous = this.#announced;
    this.#announced = [];
    for (const tool of previous) {
      this.#player.dispatchEvent(new ToolWithdrawnEvent(tool));
    }
  }

  /**
   * Announces the tools of the item `snapshot` shows, or of none where it
   * shows none, and of the PNP document `document`: a `ToolWithdrawnEvent` for
   * each announced before that no longer applies as it was announced, then a
   * `ToolAnnouncedEvent` for each that was not announced before, and a
   * `ToolRenewedEvent` for each announced whose asset URLs changed.
   */
  announce({ supports, item }: Snapshot, document: PnpDocument): void {
    const previous = this.#announced;
    this.#announced = announcedTools(supports, document, item?.markup);
    const announced = new Map(previous.map((tool) => [toolKey(tool), tool]));
    const kept = new Set(this.#announced.map(toolKey));
    for (const tool of previous) {
      if (!kept.has(toolKey(tool))) {
        this.#player.dispatchEvent(new ToolWithdrawnEvent(tool));
      }
    }
    for (const tool of this.#announced) {
      const before = announced.get(toolKey(tool));
      if (before === undefined) {
        this.#player.dispatchEvent(new ToolAnnouncedEvent(tool));
      } else if (
        before.materials.some(
          (material, index) => material !== tool.materials[index],
        )
      ) {
        this.#player.dispatchEvent(new ToolRenewedEvent(tool));
      }
    }
  }
}
