import { fileURLToPath } from "node:url";

import type { StorybookConfig } from "@storybook/web-components-vite";

import { GALLERY_ASSETS } from "../gallery/support.ts";

const CONFIG: StorybookConfig = {
  framework: "@storybook/web-components-vite",
  // The entries of this package's components, and that of the complete
  // player of `@provatia/player`, which renders them.
  stories: ["../gallery/*.stories.ts", "../../player/gallery/*.stories.ts"],
  // The complete player imports this package by its name, and the modules
  // of the part schedule and of breaks by their paths, which resolve to the
  // sources the gallery shows, so that each component is defined once.
  viteFinal: (config) => ({
    ...config,
    resolve: {
      ...config.resolve,
      alias: [
        {
          find: /^@provatia\/player-components$/,
          replacement: fileURLToPath(
            new URL("../src/index.ts", import.meta.url),
          ),
        },
        {
          find: /^@provatia\/player-components\/(part-schedule|breaks)$/,
          replacement: fileURLToPath(
            new URL("../src/shell/$1.ts", import.meta.url),
          ),
        },
      ],
    },
  }),
  // A component's entry opens on a page of its documentation and of every
  // story, each with its own.
  addons: ["@storybook/addon-docs"],
  // The images and sounds of the stories, which the item renderer loads
  // from the gallery's own origin, as it loads an item's assets from the
  // server; and the modules of the package of the player guide's portable
  // custom interaction, at asset URLs of the form the kernel serves them
  // at, which its frame loads.
  staticDirs: [
    { from: "../gallery/images", to: "/images" },
    { from: "../gallery/sounds", to: "/sounds" },
    { from: "../../../content/moons/modules", to: `${GALLERY_ASSETS}modules` },
  ],
  // The table of a component's members, which takes 1 to 2 minutes of a build
  // on CI, stands in the gallery a developer serves: the build is for the tests,
  // which do not read it.
  features: (features, { configType }) => ({
    ...features,
    docgenServer: configType === "DEVELOPMENT",
  }),
  // The gallery is built and viewed locally; it reports nothing to Storybook.
  core: { disableTelemetry: true },
};

export default CONFIG;
