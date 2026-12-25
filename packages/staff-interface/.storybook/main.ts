import type { StorybookConfig } from "@storybook/react-vite";

const CONFIG: StorybookConfig = {
  framework: "@storybook/react-vite",
  stories: ["../gallery/*.stories.tsx"],
  // A control's entry opens on a page of its documentation and of every
  // story, each with its own.
  addons: ["@storybook/addon-docs"],
  // The gallery is built and viewed locally; it reports nothing to Storybook.
  core: { disableTelemetry: true },
};

export default CONFIG;
