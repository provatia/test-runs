/**
 * The commands of a Vitest project, run in Node.js with the Playwright
 * page, that record the calls the first test module of the portable custom
 * interactions, `content/portable/modules/api.js`, reports on the console
 * of any frame of the page, sandboxed ones included, which a test in the
 * page cannot read.
 */
import type { Page } from "playwright";
import type { BrowserCommand } from "vitest/node";

/** How the module begins each line it reports a call in. */
const API_REPORT = "api ";

/** The calls reported in each page, in JSON, in order. */
const reports = new WeakMap<Page, string[]>();

/** Starts recording the module's reports in the page, once. */
const recordApiReports: BrowserCommand = ({ page }) => {
  if (reports.has(page)) {
    return;
  }
  const recorded: string[] = [];
  reports.set(page, recorded);
  page.on("console", (message) => {
    const text = message.text();
    if (text.startsWith(API_REPORT)) {
      recorded.push(text.slice(API_REPORT.length));
    }
  });
};

/** The calls the module has reported in the page so far, in order. */
const apiReports: BrowserCommand = ({ page }) =>
  (reports.get(page) ?? []).map((report) => JSON.parse(report) as unknown);

/** The commands, for the configuration of a project. */
export const API_REPORT_COMMANDS = { recordApiReports, apiReports };

declare module "vitest/browser" {
  interface BrowserCommands {
    /** Starts recording the module's reports, once for the page. */
    recordApiReports: () => Promise<void>;
    /** The calls the module has reported so far, each as it wrote it. */
    apiReports: () => Promise<unknown[]>;
  }
}
