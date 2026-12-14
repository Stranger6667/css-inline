import js from "@eslint/js";
import typescriptEslint from "@typescript-eslint/eslint-plugin";
import typescriptParser from "@typescript-eslint/parser";
import importPlugin from "eslint-plugin-import";
import prettierRecommended from "eslint-plugin-prettier/recommended";
import sonarjs from "eslint-plugin-sonarjs";
import globals from "globals";

export default [
  {
    ignores: ["target/", "wasm/", ".yarn/"],
  },
  js.configs.recommended,
  sonarjs.configs.recommended,
  prettierRecommended,
  {
    linterOptions: {
      // header.d.ts carries the generated-file `eslint-disable` banner
      reportUnusedDisableDirectives: "off",
    },
    plugins: {
      import: importPlugin,
    },
    languageOptions: {
      parser: typescriptParser,
      ecmaVersion: "latest",
      sourceType: "module",
      parserOptions: {
        ecmaFeatures: {
          jsx: true,
        },
      },
      globals: {
        ...globals.browser,
        ...globals.node,
        ...globals.jest,
        Deno: "readonly",
      },
    },
    rules: {
      "space-before-function-paren": "off",
      "no-useless-constructor": "off",
      "no-undef": "error",
      "no-console": ["error", { allow: ["error", "warn", "info", "assert"] }],
      "comma-dangle": ["error", "only-multiline"],
      "no-unused-vars": "off",
      "no-var": "error",
      "one-var-declaration-per-line": "error",
      "prefer-const": "error",
      "no-const-assign": "error",
      "no-duplicate-imports": "error",
      "no-use-before-define": ["error", { functions: false, classes: false }],
      eqeqeq: ["error", "always", { null: "ignore" }],
      "no-case-declarations": "off",
      // Not in the recommended sets
      "no-inner-declarations": "error",
      "sonarjs/no-collapsible-if": "error",
      "sonarjs/no-nested-switch": "error",
      "sonarjs/prefer-immediate-return": "error",
      "sonarjs/prefer-object-literal": "error",
      "no-restricted-syntax": [
        "error",
        {
          selector:
            "BinaryExpression[operator=/(==|===|!=|!==)/][left.raw=true], BinaryExpression[operator=/(==|===|!=|!==)/][right.raw=true]",
          message: "Don't compare for equality against boolean literals",
        },
      ],

      "import/no-duplicates": "error",
      "import/first": "error",
      "import/newline-after-import": "error",
      "import/order": [
        "error",
        {
          "newlines-between": "always",
          alphabetize: { order: "asc" },
          groups: [
            "builtin",
            "external",
            "internal",
            "parent",
            "sibling",
            "index",
          ],
        },
      ],

      "sonarjs/cognitive-complexity": "off",
      "sonarjs/no-duplicate-string": "off",
      "sonarjs/no-identical-functions": "off",
      "sonarjs/no-small-switch": "off",
    },
  },
  {
    files: ["**/*.{ts,tsx}"],
    plugins: {
      "@typescript-eslint": typescriptEslint,
    },
    languageOptions: {
      parserOptions: {
        project: "./tsconfig.json",
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: {
      "no-undef": "off",
      // TypeScript declaration merging
      "no-redeclare": "off",
      "no-useless-constructor": "off",
      "no-unused-vars": "off",
      "no-dupe-class-members": "off",
      "no-case-declarations": "off",
      "no-duplicate-imports": "off",
      "no-use-before-define": "off",

      "@typescript-eslint/adjacent-overload-signatures": "error",
      "@typescript-eslint/await-thenable": "error",
      "@typescript-eslint/consistent-type-assertions": "error",
      "@typescript-eslint/no-restricted-types": [
        "error",
        {
          types: {
            String: { message: "Use string instead", fixWith: "string" },
            Number: { message: "Use number instead", fixWith: "number" },
            Boolean: { message: "Use boolean instead", fixWith: "boolean" },
            Function: { message: "Use explicit type instead" },
          },
        },
      ],
      "@typescript-eslint/explicit-member-accessibility": [
        "error",
        {
          accessibility: "explicit",
          overrides: {
            accessors: "no-public",
            constructors: "no-public",
            methods: "no-public",
            properties: "no-public",
            parameterProperties: "explicit",
          },
        },
      ],
      "@typescript-eslint/method-signature-style": "error",
      "@typescript-eslint/no-floating-promises": "error",
      "@typescript-eslint/no-implied-eval": "error",
      "@typescript-eslint/no-for-in-array": "error",
      "@typescript-eslint/no-inferrable-types": "error",
      "@typescript-eslint/no-invalid-void-type": "error",
      "@typescript-eslint/no-misused-new": "error",
      "@typescript-eslint/no-misused-promises": "error",
      "@typescript-eslint/no-namespace": "error",
      "@typescript-eslint/no-non-null-asserted-optional-chain": "error",
      "@typescript-eslint/only-throw-error": "error",
      "@typescript-eslint/no-unnecessary-boolean-literal-compare": "error",
      "@typescript-eslint/prefer-for-of": "error",
      "@typescript-eslint/prefer-nullish-coalescing": "error",
      "@typescript-eslint/switch-exhaustiveness-check": "error",
      "@typescript-eslint/prefer-optional-chain": "error",
      "@typescript-eslint/prefer-readonly": "error",
      "@typescript-eslint/prefer-string-starts-ends-with": "off",
      "@typescript-eslint/no-array-constructor": "error",
      "@typescript-eslint/require-await": "error",
      "@typescript-eslint/return-await": "error",
      "@typescript-eslint/ban-ts-comment": [
        "error",
        {
          "ts-expect-error": false,
          "ts-ignore": true,
          "ts-nocheck": true,
          "ts-check": false,
        },
      ],
      "@typescript-eslint/naming-convention": [
        "error",
        {
          selector: "memberLike",
          format: ["camelCase", "PascalCase"],
          modifiers: ["private"],
          leadingUnderscore: "forbid",
        },
      ],
      "@typescript-eslint/no-unused-vars": [
        "error",
        {
          varsIgnorePattern: "^_",
          argsIgnorePattern: "^_",
          ignoreRestSiblings: true,
        },
      ],
      "@typescript-eslint/member-ordering": [
        "error",
        {
          default: [
            "public-static-field",
            "protected-static-field",
            "private-static-field",
            "public-static-method",
            "protected-static-method",
            "private-static-method",
            "public-instance-field",
            "protected-instance-field",
            "private-instance-field",
            "public-constructor",
            "protected-constructor",
            "private-constructor",
            "public-instance-method",
            "protected-instance-method",
            "private-instance-method",
          ],
        },
      ],
    },
  },
];
