import js from "@eslint/js";
import globals from "globals";
import reactHooks from "eslint-plugin-react-hooks";
import reactRefresh from "eslint-plugin-react-refresh";
import storybook from "eslint-plugin-storybook";
import tseslint from "typescript-eslint";

export default tseslint.config(
  {
    ignores: [
      "dist",
      "storybook-static",
      "playwright-report",
      "test-results",
      "src/routeTree.gen.ts",
      "src/api/schema.d.ts",
    ],
  },
  {
    files: ["**/*.{ts,tsx}"],
    extends: [js.configs.recommended, ...tseslint.configs.recommended],
    languageOptions: { ecmaVersion: 2022, globals: globals.browser },
    plugins: { "react-hooks": reactHooks, "react-refresh": reactRefresh },
    rules: {
      ...reactHooks.configs.recommended.rules,
      "react-refresh/only-export-components": ["warn", { allowConstantExport: true }],
      "@typescript-eslint/consistent-type-imports": "error",
    },
  },
  {
    // docs/DESIGN_SYSTEM.md 1.5: komponen hanya memakai token, bukan hex/px acak.
    files: ["src/**/*.{ts,tsx}"],
    ignores: ["src/lib/branding/**"],
    rules: {
      "no-restricted-syntax": [
        "error",
        {
          selector: "Literal[value=/#[0-9a-fA-F]{3,8}\\b/]",
          message: "Jangan pakai warna hex langsung; pakai token dari src/styles/tokens.css.",
        },
        {
          selector: "TemplateElement[value.raw=/#[0-9a-fA-F]{3,8}\\b/]",
          message: "Jangan pakai warna hex langsung; pakai token dari src/styles/tokens.css.",
        },
        {
          selector:
            "Literal[value=/\\b(?:w|h|p|px|py|pt|pb|pl|pr|m|mx|my|mt|mb|ml|mr|gap|text|rounded|top|left|right|bottom|inset)-\\[\\d+(?:\\.\\d+)?px\\]/]",
          message:
            "Jangan pakai px arbitrer di kelas Tailwind; pakai skala spacing dari tokens.css.",
        },
      ],
    },
  },
  ...storybook.configs["flat/recommended"],
);
