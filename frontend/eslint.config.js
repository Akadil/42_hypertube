// ESLint is used ONLY to enforce the architecture (Feature-Sliced Design import rules).
// General linting is done by oxlint (`npm run lint:code`).
import boundaries from 'eslint-plugin-boundaries'
import tseslint from 'typescript-eslint'

const PUBLIC_API = 'index.{ts,tsx}' // a slice may only be imported through its index file
const SEGMENT_API = '*/index.{ts,tsx}' // shared has segments (api, ui, lib, i18n), each with its own index

export default [
  { ignores: ['dist', 'node_modules', 'src/shared/api/schema.d.ts'] },
  {
    files: ['src/**/*.{ts,tsx}'],
    languageOptions: { parser: tseslint.parser },
    plugins: { boundaries },
    settings: {
      // resolves the `@/` alias so imports are classified by the file they point to
      'import/resolver': { typescript: { project: './tsconfig.app.json' } },
      'boundaries/elements': [
        { type: 'app', pattern: 'src/app', partialMatch: false },
        { type: 'pages', pattern: 'src/pages/*', capture: ['slice'], partialMatch: false },
        { type: 'features', pattern: 'src/features/*', capture: ['slice'], partialMatch: false },
        { type: 'entities', pattern: 'src/entities/*', capture: ['slice'], partialMatch: false },
        { type: 'shared', pattern: 'src/shared', partialMatch: false },
        { type: 'mocks', pattern: 'src/mocks', partialMatch: false },
        { type: 'test-utils', pattern: 'src/test', partialMatch: false },
      ],
      'boundaries/files': [{ pattern: '**/*.test.{ts,tsx}', category: 'test' }],
    },
    rules: {
      'boundaries/dependencies': [
        2,
        {
          default: 'disallow',
          policies: [
            // A slice can use its own files freely
            { allow: { dependency: { relationship: { to: 'internal' } } } },

            // Layers may only depend on layers BELOW them, and only through public APIs.
            //   app -> pages -> features -> entities -> shared
            // Slices of the same layer never import each other (no policy allows it).
            {
              from: { element: { type: 'app' } },
              allow: {
                to: [
                  { element: { types: ['pages', 'features', 'entities'], fileInternalPath: PUBLIC_API } },
                  { element: { type: 'shared', fileInternalPath: SEGMENT_API } },
                  // dynamic import of the dev-only mock server (see app/main.tsx)
                  { element: { type: 'mocks', fileInternalPath: 'browser.ts' } },
                ],
              },
            },
            {
              from: { element: { type: 'pages' } },
              allow: {
                to: [
                  { element: { types: ['features', 'entities'], fileInternalPath: PUBLIC_API } },
                  { element: { type: 'shared', fileInternalPath: SEGMENT_API } },
                ],
              },
            },
            {
              from: { element: { type: 'features' } },
              allow: {
                to: [
                  { element: { type: 'entities', fileInternalPath: PUBLIC_API } },
                  { element: { type: 'shared', fileInternalPath: SEGMENT_API } },
                ],
              },
            },
            {
              from: { element: { type: 'entities' } },
              allow: { to: { element: { type: 'shared', fileInternalPath: SEGMENT_API } } },
            },
            // Test files (and only they) may use the shared test helpers; helpers may use anything
            {
              from: { file: { categories: 'test' } },
              allow: { to: { element: { type: 'test-utils', fileInternalPath: '*.{ts,tsx}' } } },
            },
            {
              from: { element: { type: 'test-utils' } },
              allow: {
                to: [
                  { element: { type: 'entities', fileInternalPath: PUBLIC_API } },
                  { element: { type: 'shared', fileInternalPath: SEGMENT_API } },
                  { element: { type: 'app', fileInternalPath: 'i18n.ts' } }, // real translations in tests
                ],
              },
            },
            // Dev-only mock server: talks to the API through shared, nothing else
            {
              from: { element: { type: 'mocks' } },
              allow: { to: { element: { type: 'shared', fileInternalPath: SEGMENT_API } } },
            },
          ],
        },
      ],
    },
  },
]
