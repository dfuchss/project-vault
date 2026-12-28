//! Minimal bridge to `window.__TAURI__` (withGlobalTauri).

use crate::api::CallError;
use js_sys::{Object, Promise, Reflect};
use serde::Serialize;
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["__TAURI__", "core"], js_name = invoke, catch)]
    fn invoke(command: &str, args: &JsValue) -> Result<Promise, JsValue>;

    #[wasm_bindgen(js_namespace = ["__TAURI__", "event"], js_name = listen, catch)]
    fn listen_to(event: &str, handler: &js_sys::Function) -> Result<Promise, JsValue>;
}

/// Something neither the user nor a command caused. Only the message is kept: the user has no use
/// for the call stack that comes with a JavaScript error.
fn unexpected(error: impl Into<JsValue>) -> CallError {
    let error = error.into();
    let detail = match error.dyn_ref::<js_sys::Error>() {
        Some(error) => error.message().into(),
        None => error.as_string().unwrap_or_else(|| format!("{error:?}")),
    };
    CallError::Unexpected(detail)
}

/// The arguments of a command: an object with each one under its camelCase name, as Tauri
/// names the command's `snake_case` parameters.
pub(crate) struct Arguments(Object);

impl Arguments {
    pub(crate) fn new() -> Self {
        Self(Object::new())
    }

    /// Adds the argument `name` (`snake_case`, as the parameter is called).
    pub(crate) fn with(self, name: &str, value: impl Serialize) -> Result<Self, CallError> {
        let serializer = serde_wasm_bindgen::Serializer::json_compatible();
        let value = value.serialize(&serializer).map_err(unexpected)?;
        Reflect::set(&self.0, &camel_case(name).into(), &value).map_err(unexpected)?;
        Ok(self)
    }
}

fn camel_case(name: &str) -> String {
    let mut words = name.split('_');
    let mut camel = words.next().unwrap_or_default().to_owned();
    for word in words {
        let (first, rest) = word.split_at(word.len().min(1));
        camel.push_str(&first.to_ascii_uppercase());
        camel.push_str(rest);
    }
    camel
}

/// Calls `command` of the backend.
pub(crate) async fn call<R: DeserializeOwned>(
    command: &str,
    arguments: Arguments,
) -> Result<R, CallError> {
    let promise = invoke(command, &arguments.0).map_err(unexpected)?;
    match JsFuture::from(promise).await {
        Ok(value) => serde_wasm_bindgen::from_value(value).map_err(unexpected),
        // Tauri itself rejects with a text, for example for a command that is not granted.
        Err(error) => Err(serde_wasm_bindgen::from_value(error.clone())
            .map_or_else(|_| unexpected(error), CallError::Command)),
    }
}

/// Calls `handler` with the payload of every `event` of the backend, as long as the app runs.
pub(crate) async fn listen<P: DeserializeOwned + 'static>(
    event: &str,
    handler: impl Fn(P) + 'static,
) -> Result<(), CallError> {
    let closure = Closure::<dyn Fn(JsValue)>::new(move |message: JsValue| {
        let payload = Reflect::get(&message, &"payload".into()).map(serde_wasm_bindgen::from_value);
        if let Ok(Ok(payload)) = payload {
            handler(payload);
        }
    });
    let promise = listen_to(event, closure.as_ref().unchecked_ref()).map_err(unexpected)?;
    JsFuture::from(promise).await.map_err(unexpected)?;
    // The backend may call it until the page goes.
    closure.forget();
    Ok(())
}

/// Typed wrappers of commands: `fn name(argument: Type) -> Output;` becomes an `async fn` that
/// calls the command `name` and returns `Result<Output, CallError>`.
macro_rules! commands {
    ($(
        $(#[$attribute:meta])*
        $visibility:vis fn $name:ident($($argument:ident: $type:ty),* $(,)?) -> $output:ty;
    )*) => {$(
        $(#[$attribute])*
        $visibility async fn $name($($argument: $type),*) -> Result<$output, CallError> {
            let arguments = $crate::tauri::Arguments::new()
                $(.with(stringify!($argument), $argument)?)*;
            $crate::tauri::call(stringify!($name), arguments).await
        }
    )*};
}
pub(crate) use commands;

#[cfg(test)]
mod tests {
    use super::camel_case;

    #[test]
    fn arguments_are_named_as_tauri_expects() {
        assert_eq!(camel_case("path"), "path");
        assert_eq!(camel_case("account_id"), "accountId");
        assert_eq!(camel_case("utc_offset_minutes"), "utcOffsetMinutes");
    }
}
