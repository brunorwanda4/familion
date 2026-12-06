//! Background startup splash coordination and automatic offline-to-online sync recovery.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::ApiClient;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::SyncStatus;

use gpui_kit::Context;

use crate::RootView;
#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::{LocalDatabase, SyncQueueRepository, SyncWorker};
#[cfg(not(target_arch = "wasm32"))]
use crate::theme::ThemeMode;

#[cfg(not(target_arch = "wasm32"))]
const SPLASH_MIN_DURATION: Duration = Duration::from_millis(900);
#[cfg(not(target_arch = "wasm32"))]
const SPLASH_MAX_WAIT_DURATION: Duration = Duration::from_millis(2500);
#[cfg(not(target_arch = "wasm32"))]
const OFFLINE_SYNC_POLL_INTERVAL: Duration = Duration::from_secs(8);

#[cfg(not(target_arch = "wasm32"))]
enum OfflinePollAction {
    Stop,
    Idle,
    Flush(Arc<Mutex<LocalDatabase>>, ApiClient),
    Probe(ApiClient),
}

impl RootView {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn finish_startup_loading(&mut self, cx: &mut Context<Self>) {
        if !self.is_startup_loading {
            return;
        }
        self.is_startup_loading = false;
        self._startup_tasks.clear();
        crate::safe_area::platform::set_system_bars_contrast(
            self.state.theme_mode != ThemeMode::Dark,
        );
        self.apply_pending_notification_deep_link(cx);
        cx.notify();
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn schedule_startup_splash(
        &mut self,
        has_restored_token: bool,
        cx: &mut Context<Self>,
    ) {
        let min_task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SPLASH_MIN_DURATION).await;
            let _ = this.update(cx, |this, cx| {
                this.startup_min_elapsed = true;
                if !this.startup_verify_pending {
                    this.finish_startup_loading(cx);
                }
            });
        });
        self._startup_tasks.push(min_task);

        if has_restored_token {
            let max_task = cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(SPLASH_MAX_WAIT_DURATION)
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.finish_startup_loading(cx);
                });
            });
            self._startup_tasks.push(max_task);
        }
    }

    /// Starts a lightweight background loop that automatically flushes queued offline mutations
    /// and probes connectivity whenever the app is offline or has pending local changes.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn start_offline_sync_loop(&mut self, cx: &mut Context<Self>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self._offline_sync_task = None;
            if !self.state.is_authenticated || self.state.auth_token.is_none() {
                return;
            }
            self._offline_sync_task = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(OFFLINE_SYNC_POLL_INTERVAL)
                        .await;

                    let action = this
                        .update(cx, |this, _| {
                            if !this.state.is_authenticated || this.state.auth_token.is_none() {
                                return OfflinePollAction::Stop;
                            }
                            let pending = this
                                .db
                                .as_ref()
                                .and_then(|d| d.lock().ok())
                                .and_then(|locked| {
                                    SyncQueueRepository::new(&locked).pending_count().ok()
                                })
                                .unwrap_or(0);
                            if pending > 0
                                && let Some(ref db_arc) = this.db
                            {
                                return OfflinePollAction::Flush(
                                    Arc::clone(db_arc),
                                    this.api.client.clone(),
                                );
                            }
                            if this.state.sync_status == SyncStatus::Offline
                                || matches!(this.state.sync_status, SyncStatus::PendingSync(_))
                            {
                                return OfflinePollAction::Probe(this.api.client.clone());
                            }
                            OfflinePollAction::Idle
                        })
                        .unwrap_or(OfflinePollAction::Stop);

                    match action {
                        OfflinePollAction::Stop => break,
                        OfflinePollAction::Idle => continue,
                        OfflinePollAction::Flush(db_arc, client) => {
                            let Ok(api) = this.update(cx, |this, _| this.api.clone()) else {
                                break;
                            };
                            let report = api
                                .run(async move {
                                    SyncWorker::flush_pending_mutations_detailed(&db_arc, &client)
                                        .await
                                })
                                .await;

                            let keep_going = this
                                .update(cx, |this, cx| {
                                    if !this.state.is_authenticated {
                                        return false;
                                    }
                                    if report.unauthorized {
                                        this.handle_session_expired(cx);
                                        return false;
                                    }
                                    let was_offline = this.state.sync_status == SyncStatus::Offline;
                                    if (report.remapped_ids || report.synced_count > 0)
                                        && let Some(ref db_arc) = this.db
                                        && let Ok(locked) = db_arc.lock()
                                    {
                                        this.state.load_from_db(&locked);
                                    }
                                    this.state.sync_status = if report.is_offline {
                                        SyncStatus::Offline
                                    } else if report.remaining_pending > 0 {
                                        SyncStatus::PendingSync(report.remaining_pending)
                                    } else {
                                        SyncStatus::Synced
                                    };
                                    if !report.is_offline {
                                        if was_offline || this._realtime_handle.is_none() {
                                            this.start_realtime_listener(cx);
                                        }
                                        if report.synced_count > 0 || was_offline {
                                            this.refresh_active_scope(cx);
                                        }
                                    }
                                    cx.notify();
                                    true
                                })
                                .unwrap_or(false);
                            if !keep_going {
                                break;
                            }
                        }
                        OfflinePollAction::Probe(client) => {
                            let Ok(api) = this.update(cx, |this, _| this.api.clone()) else {
                                break;
                            };
                            let res = api.run(async move { client.get_me().await }).await;
                            let keep_going = this
                                .update(cx, |this, cx| {
                                    if !this.state.is_authenticated {
                                        return false;
                                    }
                                    match res {
                                        Ok(_) => {
                                            let was_offline =
                                                this.state.sync_status == SyncStatus::Offline;
                                            this.state.sync_status = SyncStatus::Synced;
                                            if was_offline || this._realtime_handle.is_none() {
                                                this.start_realtime_listener(cx);
                                            }
                                            this.refresh_active_scope(cx);
                                            this.register_current_device(cx);
                                            this.sync_android_fcm_token_to_server(cx);
                                            cx.notify();
                                        }
                                        Err(err) if err.is_unauthorized() => {
                                            this.handle_session_expired(cx);
                                            return false;
                                        }
                                        Err(_) => {}
                                    }
                                    true
                                })
                                .unwrap_or(false);
                            if !keep_going {
                                break;
                            }
                        }
                    }
                }
            }));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = cx;
    }
}
