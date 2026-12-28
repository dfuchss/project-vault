// Runs the app built with the `ui-bridge` feature (app/src-tauri/src/ui_bridge.rs) and
// talks to it over its stdin and stdout: commands go through the real Tauri IPC to the real
// command handlers, events come back. Its window stays hidden; the browser shows the UI.
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { closeSync, existsSync, openSync, readSync } from 'node:fs';
import { join } from 'node:path';
import { repoRoot } from './paths.js';

const PREFIX = '@vault-bridge ';

// Copied there by scripts/ui-test.sh from a build with `--features ui-bridge`.
const BINARY = join(repoRoot, 'target', 'ui-bridge', process.platform === 'win32' ? 'project-vault.exe' : 'project-vault');

/** Every app started, so none outlives the test run, whatever happens. */
const running = new Set();
process.on('exit', () => {
  for (const child of running) child.kill('SIGKILL');
});
for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) {
  process.on(signal, () => {
    for (const child of running) child.kill('SIGKILL');
    process.exit(1);
  });
}

/**
 * What GTK and WebKitGTK need on Linux to start at all (the windows stay hidden): the display,
 * e.g. a private Xvfb, and the session bus. Unset on macOS.
 */
const DISPLAY_ENV = ['DISPLAY', 'WAYLAND_DISPLAY', 'XAUTHORITY', 'XDG_RUNTIME_DIR', 'DBUS_SESSION_BUS_ADDRESS'];
function displayEnv() {
  return Object.fromEntries(
    DISPLAY_ENV.filter((name) => process.env[name] !== undefined).map((name) => [name, process.env[name]]),
  );
}

let checked = false;
/** Whether `file` contains `text`, read in chunks (the debug app is over 100 MB). */
function contains(file, text) {
  const needle = Buffer.from(text);
  const chunk = Buffer.alloc(1 << 20);
  const descriptor = openSync(file, 'r');
  try {
    let carry = Buffer.alloc(0);
    for (;;) {
      const read = readSync(descriptor, chunk, 0, chunk.length, null);
      if (read === 0) return false;
      const window = Buffer.concat([carry, chunk.subarray(0, read)]);
      if (window.includes(needle)) return true;
      carry = window.subarray(window.length - needle.length);
    }
  } finally {
    closeSync(descriptor);
  }
}

/**
 * Refuses a binary without the bridge: any other build of the app opens its window on the
 * screen (and would wait for a dev server). The bridge build carries the line prefix.
 */
function checkBinary() {
  if (checked) return;
  if (!existsSync(BINARY) || !contains(BINARY, PREFIX)) {
    throw new Error(`${BINARY} is not a build with --features ui-bridge; run scripts/ui-test.sh`);
  }
  checked = true;
}

export class Bridge {
  #process;
  #next = 1;
  #pending = new Map();
  #eventHandlers = [];
  #ready;
  /** The events forwarded already, so that a page loaded again does not get them twice. */
  #listening = new Map();
  /** Why the app is gone, once it is. */
  #exited = null;
  #stopping = false;
  /** Every command the UI sent, in order: { window, cmd, args, ok?, error? }. */
  calls = [];
  log = [];

  /**
   * Starts the app with `dir` as its home. `configDir` holds its settings; it is always set, so
   * the app can never reach the user's own.
   */
  static async start({ dir, configDir }) {
    checkBinary();
    const bridge = new Bridge();
    const ready = new Promise((resolve) => { bridge.#ready = resolve; });
    bridge.#process = spawn(BINARY, [], {
      cwd: dir,
      env: {
        PATH: process.env.PATH,
        ...displayEnv(),
        HOME: dir,
        TMPDIR: `${dir}/`,
        // Windows spells the temp directory TEMP/TMP, and keeps the webview's profile per app.
        TEMP: dir,
        TMP: dir,
        WEBVIEW2_USER_DATA_FOLDER: join(dir, 'webview2'),
        PROJECT_VAULT_CONFIG_DIR: configDir,
      },
      stdio: ['pipe', 'pipe', 'pipe'],
    });
    running.add(bridge.#process);
    // A write the app can no longer take (it quit, or is quitting): the pending calls fail
    // with the reason; an unhandled stream error would fail whichever test runs.
    bridge.#process.stdin.on('error', (error) => bridge.log.push(`bridge stdin: ${error.message}`));
    bridge.#process.on('exit', () => running.delete(bridge.#process));
    createInterface({ input: bridge.#process.stdout }).on('line', (line) => bridge.#line(line));
    createInterface({ input: bridge.#process.stderr }).on('line', (line) => bridge.log.push(line));
    bridge.#process.on('exit', (code, signal) => {
      bridge.#exited = `the app exited (${signal ?? code}${bridge.#stopping ? ', stopped by the test' : ''})`;
      bridge.log.push(bridge.#exited);
      for (const { reject } of bridge.#pending.values()) {
        reject(new Error(`${bridge.#exited}: ${bridge.log.slice(-5).join(' | ')}`));
      }
      bridge.#pending.clear();
    });
    let timer;
    const failed = new Promise((_, reject) => {
      timer = setTimeout(() => reject(new Error('no answer in 30 s')), 30_000);
      bridge.#process.once('exit', () => reject(new Error(bridge.#exited)));
    });
    try {
      await Promise.race([ready, failed]);
    } catch (error) {
      bridge.#process.kill('SIGKILL');
      throw new Error(`${BINARY} did not start the UI bridge: ${bridge.log.slice(-5).join(' | ')}`, { cause: error });
    } finally {
      clearTimeout(timer);
    }
    return bridge;
  }

  #line(line) {
    if (!line.startsWith(PREFIX)) {
      this.log.push(line);
      return;
    }
    const message = this.#parse(line.slice(PREFIX.length));
    if (!message) return;
    if (message.ready) {
      this.#ready();
    } else if (message.event) {
      for (const handler of this.#eventHandlers) handler(message);
    } else if (message.id && this.#pending.has(message.id)) {
      const { resolve, record } = this.#pending.get(message.id);
      this.#pending.delete(message.id);
      if (record) {
        Object.assign(record, 'error' in message ? { error: message.error } : { ok: message.ok });
      }
      resolve(message);
    } else {
      this.log.push(line);
    }
  }

  /** The message, or null for an answer that was cut off because the test stops the app. */
  #parse(text) {
    try {
      return JSON.parse(text);
    } catch (error) {
      if (!this.#stopping) throw error;
      this.log.push(`cut off while stopping: ${text.length} characters`);
      return null;
    }
  }

  #send(request, record) {
    const id = this.#next++;
    // The pages stay open while the test's fixtures stop the app: their late calls fail here,
    // not as the stream's "write after end".
    if (this.#exited) return Promise.reject(new Error(`${this.#exited}: ${this.log.slice(-5).join(' | ')}`));
    if (this.#stopping) return Promise.reject(new Error('the app is stopping'));
    return new Promise((resolve, reject) => {
      this.#pending.set(id, { resolve, reject, record });
      this.#process.stdin.write(`${JSON.stringify({ id, ...request })}\n`);
    });
  }

  /** Calls command `cmd` as window `window`; resolves to `{ ok }` or `{ error }`. */
  call(window, cmd, args) {
    const record = { window, cmd, args };
    this.calls.push(record);
    return this.#send({ window, cmd, args: args ?? {} }, record);
  }

  listen(window, event) {
    const key = `${window} ${event}`;
    if (!this.#listening.has(key)) this.#listening.set(key, this.#send({ window, listen: event }));
    return this.#listening.get(key);
  }

  /** Writes the demo vault `kind` (`demo` or `large`, see app/src-tauri/src/demo) to `path`. */
  async demo(kind, path) {
    const answer = await this.#send({ window: 'main', demo: kind, path });
    if ('error' in answer) throw new Error(answer.error);
  }

  onEvent(handler) {
    this.#eventHandlers.push(handler);
  }

  /** The calls of command `cmd` so far. */
  callsOf(cmd) {
    return this.calls.filter((call) => call.cmd === cmd);
  }

  /** Waits until every command sent so far is answered. */
  async settled() {
    while (this.#pending.size > 0) await new Promise((resolve) => setTimeout(resolve, 10));
  }

  /** Quits the app (closing stdin) and waits for it, killing it if it hangs. */
  async stop() {
    const child = this.#process;
    if (child.exitCode !== null) return;
    const exited = new Promise((resolve) => child.once('exit', resolve));
    this.#stopping = true;
    child.stdin.end();
    const timer = setTimeout(() => child.kill('SIGKILL'), 10_000);
    await exited;
    clearTimeout(timer);
  }
}
