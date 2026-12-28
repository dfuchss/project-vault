// Injected before the app loads: the `window.__TAURI__` the UI expects (withGlobalTauri),
// forwarding `invoke` and `listen` to the test runner, which hands them to the bridge.
// Runs in the page.
export function fakeTauri() {
  const handlers = new Map();
  const listening = new Set();
  window.__TAURI__ = {
    core: {
      async invoke(cmd, args) {
        // Through JSON, as Tauri sends them.
        const answer = await window.__vaultInvoke(cmd, JSON.parse(JSON.stringify(args ?? {})));
        if ('error' in answer) throw answer.error;
        return answer.ok;
      },
    },
    event: {
      async listen(event, handler) {
        if (!handlers.has(event)) handlers.set(event, new Set());
        handlers.get(event).add(handler);
        if (!listening.has(event)) {
          listening.add(event);
          await window.__vaultListen(event);
        }
        return () => handlers.get(event).delete(handler);
      },
    },
  };
  window.__vaultEmit = (event, payload) => {
    for (const handler of handlers.get(event) ?? []) handler({ event, id: 0, payload });
  };
  // The app's CSP is served with the page. Violations from the app's scripts are errors;
  // Playwright's own injected styles (no source file) are not the app's.
  document.addEventListener('securitypolicyviolation', (event) => {
    if (!event.sourceFile) return;
    console.error(`CSP violation: ${event.effectiveDirective} ${event.blockedURI} at ${event.sourceFile}:${event.lineNumber}`);
  });
  // As Tauri does with `freezePrototype`.
  Object.freeze(Object.prototype);
}
