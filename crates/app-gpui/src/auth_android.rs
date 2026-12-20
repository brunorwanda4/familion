//! Native Android Google Sign-In bridge via Android Credential Manager and JNI.

#[cfg(feature = "native")]
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AndroidGoogleAuthOutcome {
    Success { id_token: String },
    Cancelled,
    NoAccount(String),
    Error(String),
}

pub trait AndroidGoogleAuthBridge: Send + Sync {
    fn launch_google_sign_in(&self, web_client_id: &str) -> Result<(), String>;
}

#[cfg(feature = "native")]
static ANDROID_GOOGLE_AUTH_BRIDGE: OnceLock<Arc<dyn AndroidGoogleAuthBridge>> = OnceLock::new();

#[cfg(feature = "native")]
static PENDING_GOOGLE_SIGN_IN: Mutex<
    Option<tokio::sync::oneshot::Sender<AndroidGoogleAuthOutcome>>,
> = Mutex::new(None);

#[cfg(feature = "native")]
pub fn register_android_google_auth_bridge(bridge: Arc<dyn AndroidGoogleAuthBridge>) -> bool {
    ANDROID_GOOGLE_AUTH_BRIDGE.set(bridge).is_ok()
}

#[cfg(feature = "native")]
pub fn complete_android_google_sign_in(outcome: AndroidGoogleAuthOutcome) {
    if let Ok(mut pending) = PENDING_GOOGLE_SIGN_IN.lock()
        && let Some(tx) = pending.take()
    {
        let _ = tx.send(outcome);
    }
}

#[cfg(feature = "native")]
fn register_pending_sender(
    tx: tokio::sync::oneshot::Sender<AndroidGoogleAuthOutcome>,
) -> Result<(), String> {
    let mut pending = PENDING_GOOGLE_SIGN_IN
        .lock()
        .map_err(|_| "Android Google Sign-In state lock poisoned".to_string())?;
    if let Some(previous) = pending.replace(tx) {
        let _ = previous.send(AndroidGoogleAuthOutcome::Cancelled);
    }
    Ok(())
}

#[cfg(feature = "native")]
fn clear_pending_sender() {
    if let Ok(mut pending) = PENDING_GOOGLE_SIGN_IN.lock() {
        pending.take();
    }
}

#[cfg(feature = "native")]
pub async fn sign_in_with_google(web_client_id: &str) -> AndroidGoogleAuthOutcome {
    let trimmed = web_client_id.trim();
    if trimmed.is_empty() {
        return AndroidGoogleAuthOutcome::Error(
            "Google Web Client ID is not configured.".to_string(),
        );
    }

    let Some(bridge) = ANDROID_GOOGLE_AUTH_BRIDGE.get() else {
        return AndroidGoogleAuthOutcome::Error(
            "Android Google Sign-In bridge is unavailable.".to_string(),
        );
    };

    let (tx, rx) = tokio::sync::oneshot::channel();
    if let Err(err) = register_pending_sender(tx) {
        return AndroidGoogleAuthOutcome::Error(err);
    }

    if let Err(err) = bridge.launch_google_sign_in(trimmed) {
        clear_pending_sender();
        return AndroidGoogleAuthOutcome::Error(err);
    }

    rx.await.unwrap_or(AndroidGoogleAuthOutcome::Cancelled)
}

pub fn configured_web_client_id() -> Option<&'static str> {
    option_env!("GOOGLE_WEB_CLIENT_ID")
        .or(option_env!("FAMILION_GOOGLE_WEB_CLIENT_ID"))
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

pub fn resolve_web_client_id(override_id: Option<&str>) -> Option<String> {
    override_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| configured_web_client_id().map(str::to_string))
        .or_else(|| {
            std::env::var("GOOGLE_WEB_CLIENT_ID")
                .ok()
                .or_else(|| std::env::var("FAMILION_GOOGLE_WEB_CLIENT_ID").ok())
                .or_else(|| std::env::var("GOOGLE_CLIENT_ID").ok())
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        })
}

pub fn outcome_error_message_key(outcome: &AndroidGoogleAuthOutcome) -> Option<&'static str> {
    match outcome {
        AndroidGoogleAuthOutcome::Success { .. } => None,
        AndroidGoogleAuthOutcome::Cancelled => Some("auth.google_auth_cancelled_native"),
        AndroidGoogleAuthOutcome::NoAccount(_) => Some("auth.google_auth_no_account"),
        AndroidGoogleAuthOutcome::Error(_) => Some("auth.google_auth_failed"),
    }
}

#[cfg(all(test, feature = "native"))]
mod tests {
    use super::*;

    #[test]
    fn outcome_maps_to_expected_bilingual_keys() {
        assert_eq!(
            outcome_error_message_key(&AndroidGoogleAuthOutcome::Success {
                id_token: "tok".to_string()
            }),
            None
        );
        assert_eq!(
            outcome_error_message_key(&AndroidGoogleAuthOutcome::Cancelled),
            Some("auth.google_auth_cancelled_native")
        );
        assert_eq!(
            outcome_error_message_key(&AndroidGoogleAuthOutcome::NoAccount("none".to_string())),
            Some("auth.google_auth_no_account")
        );
        assert_eq!(
            outcome_error_message_key(&AndroidGoogleAuthOutcome::Error("boom".to_string())),
            Some("auth.google_auth_failed")
        );
    }

    #[test]
    fn resolve_web_client_id_prefers_nonempty_override() {
        assert_eq!(
            resolve_web_client_id(Some("  399841432122-abc.apps.googleusercontent.com  "))
                .as_deref(),
            Some("399841432122-abc.apps.googleusercontent.com")
        );
    }

    #[test]
    fn pending_sender_delivers_cancellation_and_token_outcomes() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");

        rt.block_on(async {
            let (tx1, rx1) = tokio::sync::oneshot::channel();
            register_pending_sender(tx1).expect("register sender 1");
            complete_android_google_sign_in(AndroidGoogleAuthOutcome::Cancelled);
            assert_eq!(rx1.await.expect("rx1"), AndroidGoogleAuthOutcome::Cancelled);

            let (tx2, rx2) = tokio::sync::oneshot::channel();
            register_pending_sender(tx2).expect("register sender 2");
            complete_android_google_sign_in(AndroidGoogleAuthOutcome::Success {
                id_token: "header.payload.sig".to_string(),
            });
            assert_eq!(
                rx2.await.expect("rx2"),
                AndroidGoogleAuthOutcome::Success {
                    id_token: "header.payload.sig".to_string()
                }
            );
        });
    }
}
