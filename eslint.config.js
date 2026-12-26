import { join } from "node:path";
import js from "@eslint/js";
import { defineConfig, includeIgnoreFile } from "eslint/config";
import tseslint from "typescript-eslint";

export default defineConfig(
  // What a build or a run of tests writes.
  includeIgnoreFile(join(import.meta.dirname, ".gitignore")),
  {
    ignores: [
      // The files of a package fixture, kept as the package's archive holds them.
      "conformance/fixtures/package/*/package/",
      // A module resolution file of a portable custom interaction is JSON
      // under the name ending in .js that the QTI 3 Best Practices and
      // Implementation Guide gives it (section 3.7.12.2).
      "**/module_resolution.js",
      "**/fallback_module_resolution.js",
    ],
  },
  js.configs.recommended,
  tseslint.configs.strictTypeChecked,
  tseslint.configs.stylisticTypeChecked,
  {
    languageOptions: {
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: {
      // A number reads the same interpolated as through String(), which the
      // rule's defaults allow; any other value is converted explicitly. The
      // options replace those of strictTypeChecked and merge with the rule's
      // defaults, so only the defaults that allow a value are turned off.
      "@typescript-eslint/restrict-template-expressions": [
        "error",
        {
          allowAny: false,
          allowBoolean: false,
          allowNullish: false,
          allowRegExp: false,
        },
      ],
      // A callback of one call is written in one line, whatever the call gives.
      "@typescript-eslint/no-confusing-void-expression": [
        "error",
        { ignoreArrowShorthand: true },
      ],
      // CONTRIBUTING.md, "Names and layout": a reader meets each thing
      // before its use. A mutual reference, such as a timer and the listener
      // that clears it, is exempted where it occurs, with its reason.
      "@typescript-eslint/no-use-before-define": [
        "error",
        { ignoreTypeReferences: false },
      ],
      // One order of class members. The rule orders kinds, not names: a
      // lifecycle callback is a public or protected method, so protected and
      // private methods form one group, and `render` last is left to review.
      // A field holding an arrow function counts as a method.
      "@typescript-eslint/member-ordering": [
        "error",
        {
          classes: [
            "static-field",
            "public-instance-field",
            "protected-instance-field",
            ["private-instance-field", "#private-instance-field"],
            "constructor",
            "static-method",
            [
              "public-instance-method",
              "public-instance-get",
              "public-instance-set",
            ],
            [
              "protected-instance-method",
              "protected-instance-get",
              "protected-instance-set",
              "private-instance-method",
              "private-instance-get",
              "private-instance-set",
              "#private-instance-method",
              "#private-instance-get",
              "#private-instance-set",
            ],
          ],
        },
      ],
      "@typescript-eslint/naming-convention": [
        "error",
        { selector: "typeLike", format: ["PascalCase"] },
      ],
      // The names of a named import are sorted, ignoring case and `type`.
      "sort-imports": [
        "error",
        { ignoreCase: true, ignoreDeclarationSort: true },
      ],
    },
  },
  {
    // The screens of a staff session send their requests through `api.ts`,
    // which tells the interface that the staff session has ended. What runs
    // without a staff session sends its own.
    files: ["packages/staff-interface/src/**"],
    ignores: [
      "packages/staff-interface/src/api/api.ts",
      "packages/staff-interface/src/app.tsx",
      "packages/staff-interface/src/screens/sign-in.tsx",
      "packages/staff-interface/src/screens/sign-in-link.tsx",
    ],
    rules: {
      "no-restricted-imports": [
        "error",
        {
          name: "@provatia/platform-client",
          importNames: ["request", "requestFile"],
          message: "Send the requests of a staff session through api.ts.",
        },
      ],
    },
  },
  {
    // What runs in a candidate's browser, which docs/player.md serves from
    // Safari 16.4: these came with 17.4, and each was used.
    files: [
      "packages/{attempt-controller,candidate-interface,kernel-client,platform-client,player,player-components,tokens}/{frame,src}/**",
    ],
    rules: {
      "no-restricted-properties": [
        "error",
        ...[
          { object: "AbortSignal", property: "any" },
          { object: "Promise", property: "withResolvers" },
          { property: "checkVisibility" },
        ].map((restricted) => ({
          ...restricted,
          message: "Safari has it from 17.4, and the player serves 16.4.",
        })),
      ],
    },
  },
  {
    // A component renders nothing until its host gives it a locale, and
    // placeInPage gives one. pnpm test does not run these tests, so a
    // component placed without a locale would show up only against a kernel.
    files: ["packages/player-components/test/kernel/**"],
    rules: {
      "no-restricted-syntax": [
        "error",
        {
          selector:
            "CallExpression[callee.object.object.name='document'][callee.object.property.name='body'][callee.property.name='append']",
          message: "Place components with placeInPage of test/placed-item.ts.",
        },
      ],
    },
  },
  {
    // The browser writes a date in its own language, which may be another
    // than the page's, and 01/11 is two dates.
    files: ["packages/*/src/**/*.tsx"],
    rules: {
      "no-restricted-syntax": [
        "error",
        {
          selector:
            "JSXAttribute[name.name='type'] Literal[value=/^(date|datetime-local|month|time|week)$/]",
          message: "Ask for a date or a time by DateTimeField.",
        },
        {
          selector:
            "CallExpression[callee.name='useEffect'] CallExpression[callee.property.name='focus']",
          message:
            "Move the focus in useLayoutEffect: what is typed between the drawing and an effect is lost.",
        },
      ],
    },
  },
  {
    // The device's store answers in real time beside the fake clock of these
    // tests: a clock moved past the wait for it told of a silent store.
    files: ["packages/attempt-controller/test/*.test.ts"],
    ignores: [
      // Neither has anything that answers in real time.
      "packages/attempt-controller/test/{repeated-requests,unreliable-network}.test.ts",
    ],
    rules: {
      "no-restricted-properties": [
        "error",
        {
          object: "vi",
          property: "advanceTimersByTimeAsync",
          message: "Move the clock with pass of test/clock.ts.",
        },
      ],
    },
  },
  { files: ["**/*.js"], extends: [tseslint.configs.disableTypeChecked] },
  {
    // The modules of portable custom interactions: AMD modules, which a
    // page loads as classic scripts, written for the browser.
    files: [
      "conformance/fixtures/rendering/**/modules/*.js",
      "content/*/modules/*.js",
      "crates/provatia-authoring/src/questions/recording.js",
      "packages/player-components/gallery/modules/*.js",
    ],
    languageOptions: {
      sourceType: "script",
      globals: {
        Blob: "readonly",
        clearInterval: "readonly",
        console: "readonly",
        CustomEvent: "readonly",
        define: "readonly",
        document: "readonly",
        Event: "readonly",
        fetch: "readonly",
        FileReader: "readonly",
        localStorage: "readonly",
        MediaRecorder: "readonly",
        navigator: "readonly",
        performance: "readonly",
        sessionStorage: "readonly",
        setInterval: "readonly",
        URL: "readonly",
        window: "readonly",
      },
    },
  },
  {
    // The scripts of the LTI tool's pages, which the tool serves as they are.
    files: ["crates/provatia-lti-tool/src/pages/*.js"],
    languageOptions: {
      sourceType: "script",
      globals: {
        AbortController: "readonly",
        addEventListener: "readonly",
        crypto: "readonly",
        document: "readonly",
        location: "readonly",
        setTimeout: "readonly",
        window: "readonly",
      },
    },
  },
);
