import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const testsRoot = join(dirname(fileURLToPath(import.meta.url)), '..');
export const repoRoot = join(testsRoot, '..', '..');
export const outputDir = join(testsRoot, 'output');
export const distDir = join(repoRoot, 'app', 'ui', 'dist');
