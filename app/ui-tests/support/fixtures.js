// The `app` fixture: a fresh backend per test and the UI in the browser.
import { test as base, expect } from '@playwright/test';
import { createHash } from 'node:crypto';
import { createReadStream, existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, isAbsolute, join, normalize, relative } from 'node:path';
import { Bridge } from './bridge.js';
import { fakeTauri } from './fake-tauri.js';
import { distDir, outputDir, repoRoot } from './paths.js';

const TYPES = {
  '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm',
  '.css': 'text/css', '.png': 'image/png',
};

/** The app's CSP from tauri.conf.json, with the hashes Tauri adds for inline scripts. */
function contentSecurityPolicy() {
  const config = JSON.parse(readFileSync(join(repoRoot, 'app/src-tauri/tauri.conf.json'), 'utf8'));
  const html = readFileSync(join(distDir, 'index.html'), 'utf8');
  const hashes = [...html.matchAll(/<script[^>]*>([\s\S]*?)<\/script>/g)]
    .filter((match) => match[1].trim())
    .map((match) => `'sha256-${createHash('sha256').update(match[1]).digest('base64')}'`)
    .join(' ');
  return config.app.security.csp.replace("script-src 'self'", `script-src 'self' ${hashes}`);
}

/** The file under `root` that the URL path names, or null if it names something outside. */
function servedFile(root, urlPath) {
  const file = normalize(join(root, urlPath === '/' ? 'index.html' : decodeURIComponent(urlPath)));
  const inside = relative(root, file);
  return inside && !inside.startsWith('..') && !isAbsolute(inside) ? file : null;
}

/** Serves app/ui/dist on a loopback port, with the app's CSP on the page. */
async function startServer() {
  const csp = contentSecurityPolicy();
  const server = createServer((request, response) => {
    const file = servedFile(distDir, new URL(request.url, 'http://localhost').pathname);
    if (file === null || !existsSync(file) || !statSync(file).isFile()) {
      response.writeHead(404).end('not found');
      return;
    }
    // With its length: WebKit checks trunk's `integrity` hashes against the body, and under load
    // a chunked wasm fails that check.
    const headers = {
      'content-type': TYPES[extname(file)] ?? 'application/octet-stream',
      'content-length': statSync(file).size,
      'cache-control': 'no-store',
    };
    if (extname(file) === '.html') headers['content-security-policy'] = csp;
    response.writeHead(200, headers);
    createReadStream(file).pipe(response);
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return server;
}

/** The app as a test drives it: its page, its backend and the answers of the file dialogs. */
class App {
  #dialogAnswers = [];
  /** How often the UI asked for the project's page in the browser. */
  repositoryOpened = 0;

  constructor({ page, dir, origin }) {
    Object.assign(this, { page, dir, origin, configDir: join(dir, 'config') });
  }

  /** A path in the test's own folder. */
  path(name) {
    return join(this.dir, name);
  }

  /** Lets the next file dialog answer with `path`; null cancels it. */
  answerDialog(path) {
    this.#dialogAnswers.push(path);
  }

  async #invoke(cmd, args) {
    if (cmd === 'open_repository') {
      this.repositoryOpened += 1;
      return { ok: null };
    }
    if (!/^choose_/.test(cmd)) return this.bridge.call('main', cmd, args);
    if (this.#dialogAnswers.length === 0) return { error: `no answer prepared for ${cmd}` };
    return { ok: this.#dialogAnswers.shift() };
  }

  async open() {
    this.bridge = await Bridge.start({ dir: this.dir, configDir: this.configDir });
    const { page } = this;
    page.on('pageerror', (error) => this.bridge.log.push(`page error: ${error.message}`));
    page.on('console', (message) => {
      // WebKit's own line for every refused style, also Playwright's and axe's; fake-tauri.js
      // reports those of the app with their source.
      if (message.text().startsWith('Refused to apply a stylesheet')) return;
      if (message.type() === 'error') this.bridge.log.push(`console: ${message.text()}`);
    });
    await page.exposeBinding('__vaultInvoke', (_source, cmd, args) => this.#invoke(cmd, args));
    await page.exposeBinding('__vaultListen', (_source, event) => this.bridge.listen('main', event));
    await page.addInitScript(fakeTauri);
    await this.#connect();
    await this.goto('/');
  }

  async #connect() {
    this.bridge.onEvent(({ event, payload }) => {
      if (this.page.isClosed()) return;
      this.page.evaluate(([name, data]) => window.__vaultEmit?.(name, data), [event, payload]).catch(() => {});
    });
  }

  /** Loads the page and waits until the wasm has mounted, so timeouts measure the app. */
  async goto(path) {
    await this.page.goto('about:blank');
    await this.page.goto(`${this.origin}${path}`);
    await this.page.waitForFunction(() => document.querySelector('main') !== null, null, { timeout: 60_000 });
  }

  /** Quits the app and starts it again with the same settings. */
  async restart() {
    const { log } = this.bridge;
    // What the page just saved is on its way: the round trip lets the call arrive first.
    await this.page.evaluate(() => {});
    await this.bridge.settled();
    await this.bridge.stop();
    this.bridge = await Bridge.start({ dir: this.dir, configDir: this.configDir });
    this.bridge.log.unshift(...log);
    await this.#connect();
    await this.goto('/');
  }

  /** Writes the demo vault `kind` and opens it through the picker. */
  async openDemo(kind) {
    const path = this.path(`${kind}.pvault`);
    await this.bridge.demo(kind, path);
    this.answerDialog(path);
    await this.page.getByRole('button', { name: /^(Open…|Öffnen…)$/ }).click();
    await this.page.getByRole('navigation', { name: 'Navigation' }).waitFor({ timeout: 60_000 });
    return path;
  }

  /** Errors the page logged so far. */
  errors() {
    return this.bridge.log.filter((line) => /^(page error|console):/.test(line));
  }
}

export const test = base.extend({
  /** The origin the UI is served from, one server per worker. */
  origin: [async ({}, use) => {
    const server = await startServer();
    await use(`http://127.0.0.1:${server.address().port}`);
    await new Promise((resolve) => server.close(resolve));
  }, { scope: 'worker' }],
  /** Files of the settings folder at the first start, by name. */
  settingsFiles: [{}, { option: true }],
  app: async ({ page, context, origin, settingsFiles }, use, testInfo) => {
    const dir = join(outputDir, 'run', testInfo.testId);
    rmSync(dir, { recursive: true, force: true });
    const app = new App({ page, dir, origin });
    mkdirSync(app.configDir, { recursive: true });
    for (const [name, text] of Object.entries(settingsFiles)) {
      writeFileSync(join(app.configDir, name), text.replaceAll('{dir}', dir));
    }
    // Nothing but the UI may load.
    await context.route((url) => /^https?:/.test(url.protocol) && url.origin !== origin, (route) => route.abort());
    await app.open();
    await use(app);
    await app.bridge.stop();
    if (testInfo.status !== testInfo.expectedStatus) {
      await testInfo.attach('app log', { body: app.bridge.log.join('\n') });
      await testInfo.attach('commands', { body: JSON.stringify(app.bridge.calls, null, 1) });
    }
    expect(app.errors(), 'errors in the page').toEqual([]);
  },
  /** The demo household, open: the path of its file. */
  demoVault: async ({ app }, use) => {
    await use(await app.openDemo('demo'));
  },
  /** The household with 20,000 more bookings, open. Writing it takes a while. */
  largeVault: async ({ app }, use, testInfo) => {
    testInfo.setTimeout(testInfo.timeout + 180_000);
    await use(await app.openDemo('large'));
  },
});

export { expect };
