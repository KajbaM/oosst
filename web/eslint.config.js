// AGENTS.md §5: strict TypeScript, no `any`, hooks rules.
import js from '@eslint/js';
import globals from 'globals';
import reactHooks from 'eslint-plugin-react-hooks';
import tseslint from 'typescript-eslint';

export default tseslint.config(
  { ignores: ['dist', 'pkg', 'test-results', 'playwright-report', 'src/generated'] },
  {
    files: ['**/*.{ts,tsx}'],
    extends: [js.configs.recommended, ...tseslint.configs.recommended],
    languageOptions: { ecmaVersion: 2022, globals: { ...globals.browser, ...globals.node } },
    plugins: { 'react-hooks': reactHooks },
    rules: {
      // The React Compiler rules of the plugin 7 recommended set, except
      // `set-state-in-effect`: 56 loads at the start of a view set a state
      // (openspec/GAPS.md).
      ...reactHooks.configs.flat.recommended.rules,
      'react-hooks/set-state-in-effect': 'off',
      'react-hooks/exhaustive-deps': 'warn',
      '@typescript-eslint/no-explicit-any': 'error',
      '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_', varsIgnorePattern: '^_' }],
    },
  },
  {
    // Each station request sends the client token (FR-NET-003). The pairing
    // routes and `GET /api/v1/info` need none.
    files: ['src/**/*.{ts,tsx}'],
    ignores: ['src/api.ts', 'src/pairing.ts', 'src/hub/stationMode.ts', 'src/**/*.test.{ts,tsx}'],
    rules: {
      'no-restricted-globals': [
        'error',
        { name: 'fetch', message: 'Use stationFetch or requestJson of api.ts: they send the client token.' },
      ],
    },
  },
);
