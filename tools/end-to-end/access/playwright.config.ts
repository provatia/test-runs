import { defineConfig } from "@playwright/test";

import { SIMULATION_CONFIGURATION } from "../simulations/playwright.config.ts";

/**
 * Each reference simulation taken with the keyboard alone and by touch on a
 * small screen.
 */
export default defineConfig(SIMULATION_CONFIGURATION);
