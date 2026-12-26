import { testScreenshots } from "@provatia/browser-testing/gallery-tests";

import { GALLERY, showStory } from "./stories.ts";

testScreenshots(GALLERY, showStory, [
  "content-item--choosing-words",
  "content-item--highlight-note",
  "content-item--line-reader",
  "content-item--modal-feedback",
  "content-item--no-more-highlights",
  "shell-break-control--ends-recording",
  "shell-display--every-choice",
  "shell-display--selected",
  "shell-display--selected-narrow",
  "shell-modal-feedback--default",
  "shell-modal-feedback--read-aloud",
  "shell-modal-feedback--untitled",
  "shell-progress--disabled",
  "shell-progress--instructions",
  "shell-progress--labels",
  "shell-progress--list",
  "shell-progress--several-narrow",
  "shell-progress--titled",
]);
