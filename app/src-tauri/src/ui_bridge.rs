//! The UI test bridge (cargo feature `ui-bridge`; debug builds only): the browser tests in
//! `app/ui-tests` run the UI in a browser and send its commands here, where they go through the
//! real Tauri IPC (capabilities included) to the real command handlers. The app's window stays
//! hidden and blank; the browser shows the page instead.
//!
//! The protocol is one JSON object per line, with no network socket at all. On stdin:
//! - `{"id": 1, "window": "main", "cmd": "settings", "args": {...}}` calls a command,
//! - `{"id": 2, "window": "main", "listen": "progress"}` forwards an event,
//! - `{"id": 3, "window": "main", "demo": "demo", "path": "/…/demo.pvault"}` writes a demo vault
//!   there (`"demo"` or `"large"`, see `src/demo`), without opening it.
//!
//! On stdout, each line starting with [`PREFIX`]:
//! - `{"ready": true}` once requests are answered,
//! - `{"id": 1, "ok": ...}` or `{"id": 1, "error": ...}` answers a call or a listen,
//! - `{"event": "...", "window": "main", "payload": ...}` is an event for that window.
//!
//! The app quits when stdin closes.

#[cfg(not(debug_assertions))]
compile_error!("the UI test bridge (feature ui-bridge) is for debug builds only");

use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::Path;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeError, InvokeResponse, InvokeResponseBody};
use tauri::webview::InvokeRequest;
use tauri::{AppHandle, Listener, Manager, Url};

/// What starts every line of the bridge on stdout (other output may share the stream).
const PREFIX: &str = "@vault-bridge ";

/// Commands that would show native dialogs or the browser on the test machine, or install the
/// app there; the test runner answers the former.
const REFUSED: &[&str] = &[
    "choose_new_vault",
    "choose_vault",
    "choose_statements",
    "choose_export_target",
    "open_repository",
    "plugin:self-install|install",
    "plugin:self-install|uninstall",
    "plugin:self-install|make_default",
];

/// One request line.
#[derive(Debug, PartialEq)]
struct Request {
    id: u64,
    window: String,
    cmd: Option<String>,
    args: Value,
    listen: Option<String>,
    /// The kind of demo vault to write, and where.
    demo: Option<String>,
    path: Option<String>,
}

impl Request {
    fn parse(line: &str) -> Result<Self, String> {
        let mut value: Value = serde_json::from_str(line).map_err(|error| error.to_string())?;
        let text =
            |value: &Value, key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        Ok(Self {
            id: value.get("id").and_then(Value::as_u64).ok_or("no id")?,
            window: text(&value, "window").ok_or("no window")?,
            cmd: text(&value, "cmd"),
            listen: text(&value, "listen"),
            demo: text(&value, "demo"),
            path: text(&value, "path"),
            args: value.get_mut("args").map_or(Value::Null, Value::take),
        })
    }
}

/// Starts answering requests from stdin.
pub(crate) fn start(app: &AppHandle) {
    let requests = app.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            match Request::parse(&line) {
                Ok(request) => handle(&requests, request),
                Err(error) => send(&json!({ "error": error })),
            }
        }
        requests.exit(0);
    });
    send(&json!({ "ready": true }));
}

fn handle(app: &AppHandle, request: Request) {
    let id = request.id;
    let Some(window) = app.get_webview_window(&request.window) else {
        send(&json!({ "id": id, "error": format!("no window {}", request.window) }));
        return;
    };
    if let Some(kind) = request.demo {
        write_demo(id, kind, request.path);
        return;
    }
    if let Some(event) = request.listen {
        let label = request.window.clone();
        let name = event.clone();
        window.listen(event, move |message| {
            let payload = serde_json::from_str::<Value>(message.payload()).unwrap_or(Value::Null);
            send(&json!({ "event": name, "window": label, "payload": payload }));
        });
        send(&json!({ "id": id, "ok": null }));
        return;
    }
    let Some(cmd) = request.cmd else {
        send(&json!({ "id": id, "error": "neither cmd nor listen" }));
        return;
    };
    if REFUSED.contains(&cmd.as_str()) {
        send(&json!({ "id": id, "error": format!("{cmd} is not available in UI tests") }));
        return;
    }
    // The app's own origin: Windows serves it over http, elsewhere it is a tauri:// scheme (the
    // capabilities match this local URL).
    let origin = if cfg!(windows) {
        "http://tauri.localhost/index.html"
    } else {
        "tauri://localhost/index.html"
    };
    let Ok(url) = Url::parse(origin) else {
        return;
    };
    let invoke = InvokeRequest {
        cmd,
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url,
        body: InvokeBody::Json(request.args),
        headers: tauri::http::HeaderMap::default(),
        invoke_key: app.invoke_key().to_owned(),
    };
    // On the main thread, like the webview's own IPC: synchronous commands run there.
    let dispatched = app.run_on_main_thread(move || {
        window.on_message(
            invoke,
            Box::new(move |_webview, _cmd, response, _callback, _error| {
                send(&answer(id, response));
            }),
        );
    });
    if let Err(error) = dispatched {
        send(&json!({ "id": id, "error": error.to_string() }));
    }
}

/// Writes a demo vault on a thread of its own, as the large one takes a while.
fn write_demo(id: u64, kind: String, path: Option<String>) {
    std::thread::spawn(move || {
        let written = path
            .ok_or_else(|| "a demo vault needs a path".to_owned())
            .and_then(|path| crate::demo::write(&kind, Path::new(&path)));
        send(&match written {
            Ok(()) => json!({ "id": id, "ok": null }),
            Err(error) => json!({ "id": id, "error": error }),
        });
    });
}

/// The line answering request `id` with `response`.
fn answer(id: u64, response: InvokeResponse) -> Value {
    match response {
        InvokeResponse::Ok(InvokeResponseBody::Json(text)) => {
            json!({ "id": id, "ok": serde_json::from_str::<Value>(&text).unwrap_or(Value::Null) })
        }
        InvokeResponse::Ok(InvokeResponseBody::Raw(bytes)) => json!({ "id": id, "ok": bytes }),
        InvokeResponse::Err(InvokeError(error)) => json!({ "id": id, "error": error }),
    }
}

fn send(line: &Value) {
    let mut stdout = std::io::stdout().lock();
    // The test runner reading the other end is gone if this fails; nothing to tell.
    let _ = writeln!(stdout, "{PREFIX}{line}");
    let _ = stdout.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_carry_the_id_and_the_json_value() {
        let ok = answer(
            3,
            InvokeResponse::Ok(InvokeResponseBody::Json("[1,2]".to_owned())),
        );
        assert_eq!(ok, json!({ "id": 3, "ok": [1, 2] }));
        let error = answer(4, InvokeResponse::Err(InvokeError(json!("no such vault"))));
        assert_eq!(error, json!({ "id": 4, "error": "no such vault" }));
    }

    #[test]
    fn requests_name_a_command_or_an_event() {
        let call = Request::parse(r#"{"id":1,"window":"main","cmd":"settings"}"#).expect("call");
        assert_eq!(call.cmd.as_deref(), Some("settings"));
        assert_eq!(call.args, Value::Null);
        let listen =
            Request::parse(r#"{"id":2,"window":"main","listen":"progress"}"#).expect("listen");
        assert_eq!(listen.listen.as_deref(), Some("progress"));
        assert!(Request::parse(r#"{"window":"main"}"#).is_err());
    }
}
