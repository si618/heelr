// ESLint for the mods and the scripts in this repository. `just lint-js` runs it.
// Prettier owns the layout, so no rule here is about it. `tsc` checks the types, so the
// rules here are the faults it leaves: a name that's never used, a loose comparison, and
// a binding that could be constant.
import js from "@eslint/js";
import globals from "globals";

export default [
  {
    ignores: [
      "node_modules/",
      "target/",
      // uv's environment and the built site.
      "**/.venv/",
      "website/build/",
      "mods/types/",
      // Prism, as `just vendor-prism` writes it from the package.
      "mods/heelr-review/prism.js",
    ],
  },
  js.configs.recommended,
  {
    languageOptions: { ecmaVersion: 2022, sourceType: "module" },
    rules: {
      eqeqeq: "error",
      "no-var": "error",
      "prefer-const": "error",
      // A leading underscore marks a name the code has to give and doesn't read.
      "no-unused-vars": [
        "error",
        {
          argsIgnorePattern: "^_",
          varsIgnorePattern: "^_",
          caughtErrors: "none",
        },
      ],
    },
  },
  {
    // The tests and the scripts run in Node, and the report's script in a browser. A mod
    // runs in the app's own engine, which has neither's globals.
    files: [
      "**/*.test.js",
      "mods/*.mjs",
      "assets/*.mjs",
      "scripts/*.mjs",
      ".agents/skills/**/*.mjs",
      "eslint.config.mjs",
    ],
    languageOptions: { globals: globals.node },
  },
  {
    // The app gives a mod storage under the name a browser gives it.
    files: ["mods/*/main.js"],
    languageOptions: { globals: { localStorage: "readonly" } },
  },
  {
    files: ["crates/**/*.js"],
    languageOptions: { globals: globals.browser, sourceType: "script" },
  },
];
