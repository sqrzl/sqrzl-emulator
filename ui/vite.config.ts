import { fileURLToPath, URL } from 'node:url';
import { defineConfig } from 'vite-plus';
import { askrLint } from '@askrjs/lint';
import { askr } from '@askrjs/vite';
import { sqrzlMockApi } from './dev/mock-api/plugin';

export default defineConfig(({ mode }) => ({
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
  plugins:
    mode === 'mock'
      ? [sqrzlMockApi() as unknown as ReturnType<typeof askr>, askr()]
      : [askr()],
  lint: {
    ...askrLint,
    ignorePatterns: [...askrLint.ignorePatterns, 'src/adapters/api.g.ts'],
    categories: { pedantic: 'error' },
    rules: {
      ...askrLint.rules,
      'max-lines': [
        'error',
        { max: 400, skipBlankLines: true, skipComments: true },
      ],
      'max-lines-per-function': [
        'error',
        { max: 150, skipBlankLines: true, skipComments: true },
      ],
    },
    overrides: [
      {
        files: ['tests/**', 'e2e/**', 'dev/mock-api/**'],
        rules: {
          'max-lines': ['error', { max: 1400 }],
          'max-lines-per-function': [
            'error',
            { max: 400, skipBlankLines: true },
          ],
        },
      },
    ],
  },
  fmt: {
    semi: true,
    singleQuote: true,
    trailingComma: 'es5',
    printWidth: 80,
    tabWidth: 2,
  },
  server: {
    port: 5173,
    open: true,
    proxy: {
      '/admin/v1': {
        target: 'http://127.0.0.1:9001',
        changeOrigin: true,
      },
      '/api': {
        target: 'http://127.0.0.1:9001',
        changeOrigin: true,
      },
    },
  },
  build: {
    outDir: 'dist',
    sourcemap: true,
  },
}));
