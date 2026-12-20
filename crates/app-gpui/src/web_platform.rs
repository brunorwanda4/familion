#![cfg(target_family = "wasm")]

//! Browser platform adapters implementing `umuryango_core_domain::platform`
//! traits (`WebStorage`, `WebClock`, `WebOpenUrl`) plus optional Screen Wake Lock
//! (`WebKeepAwake`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use umuryango_core_domain::platform::{PlatformClock, PlatformStorage, PlatformUrlOpener};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;

/// Browser `localStorage` adapter with an in-memory `HashMap` fallback
/// when browser storage is restricted, disabled, or quota-exceeded.
#[derive(Debug, Default)]
pub struct WebStorage {
    fallback: HashMap<String, String>,
}

impl WebStorage {
    pub fn new() -> Self {
        Self::default()
    }

    fn browser_storage() -> Option<web_sys::Storage> {
        web_sys::window().and_then(|w| w.local_storage().ok().flatten())
    }
}

impl PlatformStorage for WebStorage {
    fn get(&self, key: &str) -> Option<String> {
        if let Some(storage) = Self::browser_storage()
            && let Ok(Some(val)) = storage.get_item(key)
        {
            return Some(val);
        }
        self.fallback.get(key).cloned()
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        self.fallback.insert(key.to_string(), value.to_string());
        if let Some(storage) = Self::browser_storage() {
            // Best-effort write to localStorage; fallback HashMap still holds the value
            // if storage is full or blocked in private browsing.
            let _ = storage.set_item(key, value);
        }
        Ok(())
    }

    fn remove(&mut self, key: &str) -> Result<(), String> {
        self.fallback.remove(key);
        if let Some(storage) = Self::browser_storage() {
            let _ = storage.remove_item(key);
        }
        Ok(())
    }
}

/// Browser wall-clock adapter backed by `js_sys::Date::now()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WebClock;

impl PlatformClock for WebClock {
    fn now_millis(&self) -> f64 {
        js_sys::Date::now()
    }
}

/// Browser external-link opener using `window.open(url, "_blank", "noopener,noreferrer")`.
#[derive(Debug, Clone, Copy, Default)]
pub struct WebOpenUrl;

impl PlatformUrlOpener for WebOpenUrl {
    fn open_url(&self, url: &str) -> Result<(), String> {
        let window = web_sys::window().ok_or_else(|| "No browser window available".to_string())?;
        window
            .open_with_url_and_target_and_features(url, "_blank", "noopener,noreferrer")
            .map(|_| ())
            .map_err(|err| format!("window.open failed: {:?}", err))
    }
}

/// Optional Screen Wake Lock manager that requests a screen wake lock via
/// `navigator.wakeLock.request("screen")` and re-acquires it on `visibilitychange`.
pub struct WebKeepAwake {
    sentinel: Rc<RefCell<Option<JsValue>>>,
    _visibility_listener: Option<Closure<dyn FnMut(web_sys::Event)>>,
}

impl WebKeepAwake {
    pub fn start() -> Self {
        let sentinel: Rc<RefCell<Option<JsValue>>> = Rc::new(RefCell::new(None));
        Self::request_lock(Rc::clone(&sentinel));

        let listener = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|doc| {
                let sentinel_ref = Rc::clone(&sentinel);
                let cb = Closure::wrap(Box::new(move |_event: web_sys::Event| {
                    if let Some(doc) = web_sys::window().and_then(|w| w.document())
                        && let Ok(vis) =
                            js_sys::Reflect::get(doc.as_ref(), &"visibilityState".into())
                        && vis.as_string().as_deref() == Some("visible")
                    {
                        Self::request_lock(Rc::clone(&sentinel_ref));
                    }
                }) as Box<dyn FnMut(web_sys::Event)>);

                let target: &web_sys::EventTarget = doc.as_ref();
                if target
                    .add_event_listener_with_callback(
                        "visibilitychange",
                        cb.as_ref().unchecked_ref(),
                    )
                    .is_ok()
                {
                    Some(cb)
                } else {
                    None
                }
            });

        Self {
            sentinel,
            _visibility_listener: listener,
        }
    }

    fn request_lock(sentinel_slot: Rc<RefCell<Option<JsValue>>>) {
        spawn_local(async move {
            let Some(window) = web_sys::window() else {
                return;
            };
            let nav = window.navigator();
            let Ok(wake_lock) = js_sys::Reflect::get(nav.as_ref(), &"wakeLock".into()) else {
                return;
            };
            if wake_lock.is_undefined() || wake_lock.is_null() {
                return;
            }
            let Ok(req_fn) = js_sys::Reflect::get(&wake_lock, &"request".into()) else {
                return;
            };
            let Ok(func) = req_fn.dyn_into::<js_sys::Function>() else {
                return;
            };
            let Ok(promise_val) = func.call1(&wake_lock, &"screen".into()) else {
                return;
            };
            let Ok(promise) = promise_val.dyn_into::<js_sys::Promise>() else {
                return;
            };
            if let Ok(val) = wasm_bindgen_futures::JsFuture::from(promise).await {
                *sentinel_slot.borrow_mut() = Some(val);
            }
        });
    }

    pub fn is_active(&self) -> bool {
        self.sentinel.borrow().is_some()
    }
}
