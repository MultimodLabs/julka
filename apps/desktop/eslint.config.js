import prettier from 'eslint-config-prettier';
import path from 'node:path';
import js from '@eslint/js';
import svelte from 'eslint-plugin-svelte';
import { defineConfig, includeIgnoreFile } from 'eslint/config';
import globals from 'globals';
import ts from 'typescript-eslint';
import { loadConfig } from '@sveltejs/load-config';

const svelteConfig = (await loadConfig('./', { traverse: false }))?.config;

const tauri = [
  {
    regex: '(^|/)bindings(\\.[cm]?[jt]s)?$',
    importNames: ['commands', 'events'],
    allowTypeImports: true,
    message: 'Only src/lib/backend talks to Tauri.'
  },
  { regex: '^@tauri-apps/', message: 'Only src/lib/backend talks to Tauri.' }
];

const display = {
  regex: '(\\.svelte$|(^|/)components/)',
  message: 'Logic does not depend on the display.'
};

const gitignorePath = path.resolve(import.meta.dirname, '.gitignore');

export default defineConfig(
  includeIgnoreFile(gitignorePath),
  { ignores: ['src/lib/bindings.ts', 'src/lib/components/ai-elements/**'] },
  js.configs.recommended,
  ts.configs.recommendedTypeChecked,
  svelte.configs.recommended,
  prettier,
  svelte.configs.prettier,
  {
    languageOptions: {
      parserOptions: { projectService: true },
      globals: { ...globals.browser, ...globals.node }
    },
    rules: {
      'no-undef': 'off'
    }
  },
  {
    files: ['**/*.svelte', '**/*.svelte.ts', '**/*.svelte.js'],
    languageOptions: {
      parserOptions: {
        projectService: true,
        extraFileExtensions: ['.svelte'],
        parser: ts.parser,
        svelteConfig
      }
    }
  },
  {
    files: ['eslint.config.js', 'prettier.config.js'],
    extends: [ts.configs.disableTypeChecked]
  },
  {
    files: ['src/lib/components/ui/**'],
    rules: {
      'svelte/no-navigation-without-resolve': 'off',
      '@typescript-eslint/no-unsafe-argument': 'off',
      '@typescript-eslint/no-unsafe-assignment': 'off',
      '@typescript-eslint/no-unsafe-call': 'off'
    }
  },
  {
    files: ['src/**/*.{ts,js,svelte}'],
    ignores: ['src/lib/backend/**', 'src/lib/bindings.ts'],
    rules: {
      '@typescript-eslint/no-restricted-imports': ['error', { patterns: tauri }]
    }
  },
  {
    files: ['src/lib/**/*.{ts,js}'],
    ignores: ['src/lib/backend/**', 'src/lib/bindings.ts', 'src/lib/components/**'],
    rules: {
      '@typescript-eslint/no-restricted-imports': ['error', { patterns: [...tauri, display] }]
    }
  }
);
