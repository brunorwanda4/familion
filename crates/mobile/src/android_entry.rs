use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gpui::{App, AppContext, Application, WindowAppearance, WindowOptions};
use gpui_mobile::android::jni as mobile_jni;
use jni::objects::{JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jstring};
use jni::{JNIEnv, JavaVM};
use log::{error, info, warn};
use umuryango_app::RootView;
use umuryango_app::assets::AppAssets;
use umuryango_app::auth_android::{
    AndroidGoogleAuthBridge, AndroidGoogleAuthOutcome, complete_android_google_sign_in,
    register_android_google_auth_bridge,
};
use umuryango_app::db_facade::LocalDatabase;
use umuryango_app::http_client::ReqwestHttpClient;
use umuryango_app::notifications_native::{
    AndroidNotificationBridge, notify_android_fcm_token, notify_android_notification_tap,
    notify_android_permission_result, parse_notification_tap_json,
    register_android_notification_bridge,
};
use umuryango_app::safe_area::{SafeAreaInsets, SoftKeyboardType};
use umuryango_app::sms_capture::{
    AndroidSmsBridge, notify_android_sms_action, notify_android_sms_permission_result,
    register_android_sms_bridge,
};
use umuryango_app::state::{AppState, ThemePreferenceMode};
use umuryango_app::theme::{ThemeMode, archivo_font_bytes};
use umuryango_app::updater::android::{
    AndroidInstallOutcome, AndroidUpdateBridge, register_android_update_bridge,
};

struct AndroidPlatformBridge {
    app: android_activity::AndroidApp,
}

impl AndroidPlatformBridge {
    fn with_env<T>(
        &self,
        operation: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> Result<T, ::jni::errors::Error>,
    ) -> Result<T, String> {
        let vm = unsafe { JavaVM::from_raw(self.app.vm_as_ptr().cast()) }
            .map_err(|e| format!("Failed to access Android JavaVM: {e}"))?;
        let mut env = vm
            .attach_current_thread()
            .map_err(|e| format!("Failed to attach Android JNI thread: {e}"))?;
        let activity = unsafe { JObject::from_raw(self.app.activity_as_ptr().cast()) };
        match operation(&mut env, &activity) {
            Ok(value) => Ok(value),
            Err(err) => {
                if env.exception_check().unwrap_or(false) {
                    let _ = env.exception_describe();
                    let _ = env.exception_clear();
                }
                Err(format!("Android JNI call failed: {err}"))
            }
        }
    }

    fn set_system_bars_contrast(&self, dark_icons: bool) {
        if let Err(err) = self.with_env(|env, activity| {
            env.call_method(
                activity,
                "setSystemBarsContrast",
                "(Z)V",
                &[JValue::Bool(if dark_icons { 1 } else { 0 })],
            )?;
            Ok(())
        }) {
            warn!("Unable to update Android system bar contrast: {err}");
        }
    }

    fn set_preferred_soft_keyboard_type(&self, kind: SoftKeyboardType) {
        let code = match kind {
            SoftKeyboardType::Default => 0,
            SoftKeyboardType::EmailAddress => 1,
            SoftKeyboardType::Phone => 2,
            SoftKeyboardType::NumberPad => 3,
            SoftKeyboardType::Url => 4,
            SoftKeyboardType::Decimal => 5,
        };
        if let Err(err) = self.with_env(|env, activity| {
            env.call_method(
                activity,
                "gpuiSetPreferredKeyboardType",
                "(I)V",
                &[JValue::Int(code)],
            )?;
            Ok(())
        }) {
            warn!("Unable to update Android preferred keyboard type: {err}");
        }
    }
}

impl AndroidUpdateBridge for AndroidPlatformBridge {
    fn update_cache_dir(&self) -> Result<PathBuf, String> {
        self.with_env(|env, activity| {
            let value = env
                .call_method(activity, "updateCachePath", "()Ljava/lang/String;", &[])?
                .l()?;
            let jstr = JString::from(value);
            let path: String = env.get_string(&jstr)?.into();
            Ok(PathBuf::from(path))
        })
    }

    fn install_apk(&self, apk_path: &std::path::Path) -> Result<AndroidInstallOutcome, String> {
        let path_str = apk_path.to_string_lossy().into_owned();
        self.with_env(|env, activity| {
            let jpath = env.new_string(path_str)?;
            let code = env
                .call_method(
                    activity,
                    "requestInstallUpdate",
                    "(Ljava/lang/String;)I",
                    &[JValue::Object(&jpath)],
                )?
                .i()?;
            Ok(match code {
                0 => AndroidInstallOutcome::Launched,
                1 => AndroidInstallOutcome::PermissionRequired,
                _ => AndroidInstallOutcome::ManualRequired,
            })
        })
    }

    fn open_external_url(&self, url: &str) -> Result<(), String> {
        let url_str = url.to_owned();
        self.with_env(|env, activity| {
            let jurl = env.new_string(url_str)?;
            env.call_method(
                activity,
                "openExternalUrl",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&jurl)],
            )?;
            Ok(())
        })
    }
}

impl AndroidGoogleAuthBridge for AndroidPlatformBridge {
    fn launch_google_sign_in(&self, web_client_id: &str) -> Result<(), String> {
        let client_id = web_client_id.to_owned();
        self.with_env(|env, activity| {
            let jclient_id = env.new_string(client_id)?;
            env.call_method(
                activity,
                "launchGoogleSignIn",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&jclient_id)],
            )?;
            Ok(())
        })
    }
}

impl AndroidNotificationBridge for AndroidPlatformBridge {
    fn has_permission(&self) -> bool {
        self.with_env(|env, activity| {
            env.call_method(activity, "hasNotificationPermission", "()Z", &[])?
                .z()
        })
        .unwrap_or(false)
    }

    fn request_permission(&self) -> Result<(), String> {
        self.with_env(|env, activity| {
            env.call_method(activity, "requestNotificationPermission", "()V", &[])?;
            Ok(())
        })
    }

    fn fetch_fcm_token(&self) -> Result<(), String> {
        self.with_env(|env, activity| {
            env.call_method(activity, "fetchFcmToken", "()V", &[])?;
            Ok(())
        })
    }

    fn sync_reminders_json(&self, reminders_json: &str) -> Result<(), String> {
        let payload = reminders_json.to_owned();
        self.with_env(|env, activity| {
            let jpayload = env.new_string(payload)?;
            env.call_method(
                activity,
                "syncLocalReminders",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&jpayload)],
            )?;
            Ok(())
        })
    }

    fn cancel_all_reminders(&self) -> Result<(), String> {
        self.with_env(|env, activity| {
            env.call_method(activity, "cancelAllLocalReminders", "()V", &[])?;
            Ok(())
        })
    }

    fn consume_launch_deep_link(&self) -> Option<(String, Option<String>)> {
        let raw = self
            .with_env(|env, activity| {
                let value = env
                    .call_method(
                        activity,
                        "consumePendingNotificationTapJson",
                        "()Ljava/lang/String;",
                        &[],
                    )?
                    .l()?;
                Ok(jni_string_to_rust(env, JString::from(value)))
            })
            .ok()?;
        parse_notification_tap_json(&raw)
    }

    fn show_system_notification(
        &self,
        channel_id: &str,
        notification_id: i32,
        title: &str,
        body: &str,
        target_screen: &str,
        item_id: Option<&str>,
        high_priority: bool,
    ) -> Result<(), String> {
        let channel_id = channel_id.to_owned();
        let title = title.to_owned();
        let body = body.to_owned();
        let target_screen = target_screen.to_owned();
        let item_id = item_id.unwrap_or("").to_owned();
        self.with_env(|env, activity| {
            let jchannel = env.new_string(channel_id)?;
            let jtitle = env.new_string(title)?;
            let jbody = env.new_string(body)?;
            let jtarget = env.new_string(target_screen)?;
            let jitem = env.new_string(item_id)?;
            env.call_method(
                activity,
                "showSystemNotification",
                "(Ljava/lang/String;ILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)V",
                &[
                    JValue::Object(&jchannel),
                    JValue::Int(notification_id),
                    JValue::Object(&jtitle),
                    JValue::Object(&jbody),
                    JValue::Object(&jtarget),
                    JValue::Object(&jitem),
                    JValue::Bool(u8::from(high_priority)),
                ],
            )?;
            Ok(())
        })
    }
}

impl AndroidSmsBridge for AndroidPlatformBridge {
    fn has_permission(&self) -> bool {
        self.with_env(|env, activity| {
            let granted = env
                .call_method(activity, "hasSmsPermission", "()Z", &[])?
                .z()?;
            Ok(granted)
        })
        .unwrap_or(false)
    }

    fn request_permission(&self) -> Result<(), String> {
        self.with_env(|env, activity| {
            env.call_method(activity, "requestSmsPermission", "()V", &[])?;
            Ok(())
        })
    }

    fn sync_config_json(&self, config_json: &str) -> Result<(), String> {
        let payload = config_json.to_owned();
        self.with_env(|env, activity| {
            let jpayload = env.new_string(payload)?;
            env.call_method(
                activity,
                "syncSmsCaptureConfig",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&jpayload)],
            )?;
            Ok(())
        })
    }

    fn take_pending_json(&self) -> Option<String> {
        let raw = self
            .with_env(|env, activity| {
                let value = env
                    .call_method(activity, "takePendingSmsJson", "()Ljava/lang/String;", &[])?
                    .l()?;
                Ok(jni_string_to_rust(env, JString::from(value)))
            })
            .ok()?;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed == "[]" {
            None
        } else {
            Some(trimmed.to_string())
        }
    }

    fn remove_pending(&self, fingerprint: &str) -> Result<(), String> {
        let fp = fingerprint.to_owned();
        self.with_env(|env, activity| {
            let jfp = env.new_string(fp)?;
            env.call_method(
                activity,
                "removePendingSms",
                "(Ljava/lang/String;)V",
                &[JValue::Object(&jfp)],
            )?;
            Ok(())
        })
    }

    fn consume_launch_sms_action(&self) -> Option<(String, String)> {
        let raw = self
            .with_env(|env, activity| {
                let value = env
                    .call_method(
                        activity,
                        "consumeLaunchSmsActionJson",
                        "()Ljava/lang/String;",
                        &[],
                    )?
                    .l()?;
                Ok(jni_string_to_rust(env, JString::from(value)))
            })
            .ok()?;
        let val: serde_json::Value = serde_json::from_str(raw.trim()).ok()?;
        let fp = val.get("fingerprint")?.as_str()?.trim().to_string();
        if fp.is_empty() {
            return None;
        }
        let scope = val
            .get("scope")
            .and_then(|v| v.as_str())
            .unwrap_or("personal")
            .trim()
            .to_string();
        Some((fp, scope))
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_SmsCaptureBridge_nativeProcessSms(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    sender: JString<'_>,
    body: JString<'_>,
    received_at_iso: JString<'_>,
    config_json: JString<'_>,
    pending_json: JString<'_>,
) -> jstring {
    let sender_s = jni_string_to_rust(&mut env, sender);
    let body_s = jni_string_to_rust(&mut env, body);
    let received_s = jni_string_to_rust(&mut env, received_at_iso);
    let config_s = jni_string_to_rust(&mut env, config_json);
    let pending_s = jni_string_to_rust(&mut env, pending_json);

    let cfg: umuryango_core_domain::sms::SmsCaptureConfig =
        serde_json::from_str(&config_s).unwrap_or_default();
    let pending: Vec<umuryango_core_domain::sms::PendingSms> =
        serde_json::from_str::<Vec<serde_json::Value>>(&pending_s)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|v| serde_json::from_value(v).ok())
            .collect();
    let ts = chrono::DateTime::parse_from_rfc3339(&received_s)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(|_| chrono::Utc::now());

    let action = umuryango_core_domain::sms::process_sms(&sender_s, &body_s, ts, &cfg, &pending);
    let out_json = serde_json::to_string(&action).unwrap_or_else(|_| r#"{"action":"skip"}"#.into());
    env.new_string(out_json)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_SmsCaptureBridge_nativeOnSmsAction(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    fingerprint: JString<'_>,
    scope: JString<'_>,
) {
    let fp = jni_string_to_rust(&mut env, fingerprint);
    let sc = jni_string_to_rust(&mut env, scope);
    notify_android_sms_action(fp, sc);
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_SmsCaptureBridge_nativeOnSmsPermissionResult(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    granted: jboolean,
) {
    notify_android_sms_permission_result(granted != 0);
}

fn jni_string_to_rust(env: &mut JNIEnv<'_>, input: JString<'_>) -> String {
    if input.is_null() {
        return String::new();
    }
    env.get_string(&input).map(Into::into).unwrap_or_default()
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_GoogleAuthBridge_nativeOnGoogleSignInSuccess(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    id_token: JString<'_>,
) {
    let token = jni_string_to_rust(&mut env, id_token);
    if token.trim().is_empty() {
        complete_android_google_sign_in(AndroidGoogleAuthOutcome::Error(
            "Empty Google ID token".to_string(),
        ));
    } else {
        complete_android_google_sign_in(AndroidGoogleAuthOutcome::Success { id_token: token });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_GoogleAuthBridge_nativeOnGoogleSignInCancelled(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
) {
    complete_android_google_sign_in(AndroidGoogleAuthOutcome::Cancelled);
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_GoogleAuthBridge_nativeOnGoogleSignInNoAccount(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    message: JString<'_>,
) {
    let msg = jni_string_to_rust(&mut env, message);
    complete_android_google_sign_in(AndroidGoogleAuthOutcome::NoAccount(msg));
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_GoogleAuthBridge_nativeOnGoogleSignInError(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    message: JString<'_>,
) {
    let msg = jni_string_to_rust(&mut env, message);
    complete_android_google_sign_in(AndroidGoogleAuthOutcome::Error(msg));
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_GpuiActivity_nativeOnFcmToken(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    token: JString<'_>,
) {
    let value = jni_string_to_rust(&mut env, token);
    notify_android_fcm_token(value);
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_GpuiActivity_nativeOnNotificationPermissionResult(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    granted: jboolean,
) {
    notify_android_permission_result(granted != 0);
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_GpuiActivity_nativeOnNotificationTap(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    target_screen: JString<'_>,
    item_id: JString<'_>,
) {
    let target = jni_string_to_rust(&mut env, target_screen);
    let item = jni_string_to_rust(&mut env, item_id);
    notify_android_notification_tap(target, (!item.trim().is_empty()).then_some(item));
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_GpuiActivity_nativeSetInsets(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    ime_bottom: i32,
) {
    let insets = SafeAreaInsets::new(
        (top.max(0)) as f32,
        (bottom.max(0)) as f32,
        (left.max(0)) as f32,
        (right.max(0)) as f32,
    )
    .with_ime((ime_bottom.max(0)) as f32);
    umuryango_app::safe_area::platform::set_system_window_insets(insets);
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_MainActivity_nativeOnBack(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
) -> u8 {
    u8::from(umuryango_app::safe_area::platform::request_android_back())
}

#[unsafe(no_mangle)]
pub extern "C" fn Java_dev_gpui_mobile_GpuiActivity_nativeOnBack(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
) -> u8 {
    u8::from(umuryango_app::safe_area::platform::request_android_back())
}

fn open_mobile_database(app: &android_activity::AndroidApp) -> LocalDatabase {
    if let Some(data_dir) = app.internal_data_path() {
        if let Err(err) = std::fs::create_dir_all(&data_dir) {
            warn!(
                "Failed to create internal data directory {}: {err:?}; falling back to in-memory SQLite",
                data_dir.display()
            );
        } else {
            let db_path = data_dir.join("umuryango_offline.db");
            match LocalDatabase::open(&db_path) {
                Ok(db) => {
                    info!(
                        "Opened persistent mobile SQLite database at {}",
                        db_path.display()
                    );
                    return db;
                }
                Err(err) => {
                    warn!(
                        "Failed to open persistent mobile SQLite database {}: {err:?}; falling back to in-memory",
                        db_path.display()
                    );
                }
            }
        }
    } else {
        warn!("Android internal_data_path() returned None; falling back to in-memory SQLite");
    }

    LocalDatabase::open_in_memory().unwrap_or_else(|err| {
        error!("Failed to open in-memory SQLite database on Android: {err:?}");
        panic!("in-memory SQLite should open: {err:?}")
    })
}

#[unsafe(no_mangle)]
#[allow(improper_ctypes_definitions)]
pub extern "C" fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("familion"),
    );

    mobile_jni::install_panic_hook();
    info!("android_main: initializing Familion mobile runtime");

    // Note: `android-activity` already initializes `ndk_context` before calling `android_main`.
    // Calling `ndk_context::initialize_android_context` again would panic on `assert!(previous.is_none())`.
    let bridge = Arc::new(AndroidPlatformBridge { app: app.clone() });
    if !register_android_update_bridge(Arc::clone(&bridge) as Arc<dyn AndroidUpdateBridge>) {
        warn!("Android update bridge was already registered");
    }
    if !register_android_google_auth_bridge(Arc::clone(&bridge) as Arc<dyn AndroidGoogleAuthBridge>)
    {
        warn!("Android Google Auth bridge was already registered");
    }
    if !register_android_notification_bridge(
        Arc::clone(&bridge) as Arc<dyn AndroidNotificationBridge>
    ) {
        warn!("Android notification bridge was already registered");
    }
    if !register_android_sms_bridge(Arc::clone(&bridge) as Arc<dyn AndroidSmsBridge>) {
        warn!("Android SMS bridge was already registered");
    }
    let contrast_bridge = Arc::clone(&bridge);
    umuryango_app::safe_area::platform::register_system_bars_contrast_handler(Arc::new(
        move |dark_icons| contrast_bridge.set_system_bars_contrast(dark_icons),
    ));
    let keyboard_pref_bridge = Arc::clone(&bridge);
    umuryango_app::safe_area::platform::register_preferred_soft_keyboard_handler(Arc::new(
        move |kind| keyboard_pref_bridge.set_preferred_soft_keyboard_type(kind),
    ));
    umuryango_app::safe_area::platform::register_show_soft_keyboard_handler(Arc::new(
        move |kind| {
            let mobile_kind = match kind {
                SoftKeyboardType::Default => gpui_mobile::KeyboardType::Default,
                SoftKeyboardType::EmailAddress => gpui_mobile::KeyboardType::EmailAddress,
                SoftKeyboardType::Phone => gpui_mobile::KeyboardType::Phone,
                SoftKeyboardType::NumberPad => gpui_mobile::KeyboardType::NumberPad,
                SoftKeyboardType::Url => gpui_mobile::KeyboardType::URL,
                SoftKeyboardType::Decimal => gpui_mobile::KeyboardType::Decimal,
            };
            gpui_mobile::show_keyboard_with_type(mobile_kind);
        },
    ));

    let db = open_mobile_database(&app);
    let db_arc = Arc::new(Mutex::new(db));

    let _platform = mobile_jni::init_platform(&app);
    info!("android_main: gpui-mobile AndroidPlatform initialized");

    let initial_system_dark = mobile_jni::query_night_mode_via_jni();
    let Some(shared) = mobile_jni::shared_platform() else {
        error!("android_main: gpui_mobile shared_platform() returned None");
        return;
    };

    info!("android_main: starting GPUI Application event loop");
    Application::with_platform(shared.into_rc())
        .with_assets(AppAssets)
        .with_http_client(Arc::new(ReqwestHttpClient::with_db(Arc::clone(&db_arc))))
        .run(move |cx: &mut App| {
            info!("android_main: GPUI surface ready, initializing UI");
            gpui_kit::init(cx);
            if let Err(err) = cx.text_system().add_fonts(archivo_font_bytes()) {
                warn!("Failed to load bundled Archivo fonts on Android: {err:?}");
            }

            let mut state = AppState::default();
            if state.theme_preference == ThemePreferenceMode::System {
                let target_mode = if initial_system_dark {
                    ThemeMode::Dark
                } else {
                    ThemeMode::Light
                };
                state.set_theme_mode(target_mode, None);
            }

            let db_for_window = Arc::clone(&db_arc);
            match gpui_kit::open_window(
                WindowOptions {
                    window_bounds: None,
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let appearance_dark = matches!(
                        window.appearance(),
                        WindowAppearance::Dark | WindowAppearance::VibrantDark
                    );
                    if state.theme_preference == ThemePreferenceMode::System {
                        let target_mode = if appearance_dark {
                            ThemeMode::Dark
                        } else {
                            ThemeMode::Light
                        };
                        state.set_theme_mode(target_mode, None);
                    }
                    cx.new(|cx| RootView::new(state, Some(db_for_window), window, cx))
                },
            ) {
                Ok(_handle) => info!("android_main: RootView window opened"),
                Err(err) => error!("android_main: failed to open RootView window: {err:#}"),
            }

            cx.activate(true);
        });

    info!("android_main: GPUI Application event loop exited");
}
