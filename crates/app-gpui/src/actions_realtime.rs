//! WebSocket real-time notification listener and backend notification sync for `RootView` and `AppState`.

use gpui_kit::Context;
use umuryango_core_domain::models::UserNotificationView;
use umuryango_core_domain::realtime::RealtimeEvent;

use crate::RootView;
#[cfg(not(target_arch = "wasm32"))]
use crate::api_bridge::resolve_api_urls;
use crate::state::{AppState, NotificationItem};
#[cfg(not(target_arch = "wasm32"))]
use crate::state::{Screen, SettingsSubpage};

impl AppState {
    pub(crate) fn merge_backend_notifications(&mut self, rows: &[UserNotificationView]) {
        let mut newest_unshown: Option<&UserNotificationView> = None;

        for row in rows {
            let already_live = self.notifications.iter().any(|existing| {
                existing.id == row.id
                    || (existing.event == row.event
                        && (row.created_at - existing.timestamp).num_seconds().abs() < 120)
            });
            if already_live {
                self.shown_db_notification_ids.insert(row.id);
                continue;
            }
            if !row.is_read && self.shown_db_notification_ids.insert(row.id) {
                let replace = newest_unshown
                    .map(|cur| row.created_at > cur.created_at)
                    .unwrap_or(true);
                if replace {
                    newest_unshown = Some(row);
                }
            }
        }

        let mut merged: Vec<NotificationItem> = rows
            .iter()
            .map(|row| NotificationItem {
                id: row.id,
                event: row.event.clone(),
                message: row.event.format_notification(self.locale),
                timestamp: row.created_at,
                is_read: row.is_read,
            })
            .collect();

        for existing in &self.notifications {
            let covered_by_db = rows.iter().any(|row| {
                row.id == existing.id
                    || (row.event == existing.event
                        && (row.created_at - existing.timestamp).num_seconds().abs() < 120)
            });
            if !covered_by_db {
                merged.push(existing.clone());
            }
        }

        merged.sort_by_key(|a| std::cmp::Reverse(a.timestamp));
        self.unread_notifications_count = merged.iter().filter(|n| !n.is_read).count();
        self.notifications = merged;

        if let Some(latest) = newest_unshown {
            let is_err = matches!(latest.event, RealtimeEvent::FamilyJoinDeclined { .. });
            self.set_toast(latest.event.format_notification(self.locale), is_err);
        }
    }
}

impl RootView {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn start_realtime_listener(&mut self, cx: &mut Context<Self>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.stop_realtime_listener();
            let Some(token) = self.state.auth_token.clone() else {
                return;
            };
            let (_, ws_url) = resolve_api_urls();
            let connect_fut = self
                .api
                .run(async move { crate::spawn_realtime_listener(ws_url, token) });

            self._realtime_task = Some(cx.spawn(async move |this, cx| {
                let (handle, mut rx) = connect_fut.await;
                let stored = this
                    .update(cx, |this, _| {
                        if !this.state.is_authenticated {
                            handle.disconnect();
                            return false;
                        }
                        this._realtime_handle = Some(handle);
                        true
                    })
                    .unwrap_or(false);
                if !stored {
                    return;
                }

                while let Some(event) = rx.recv().await {
                    let keep_going = this
                        .update(cx, |this, cx| {
                            if !this.state.is_authenticated {
                                return false;
                            }
                            let should_refresh = matches!(
                                event,
                                RealtimeEvent::FamilyJoinRequested { .. }
                                    | RealtimeEvent::FamilyJoinApproved { .. }
                                    | RealtimeEvent::FamilyJoinDeclined { .. }
                            );
                            let approved_family_id = match &event {
                                RealtimeEvent::FamilyJoinApproved { family_id, .. } => {
                                    Some(*family_id)
                                }
                                _ => None,
                            };
                            let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                            this.state.apply_realtime_event(event, db_lock.as_deref());
                            drop(db_lock);

                            if let Some(fid) = approved_family_id {
                                this.state
                                    .my_join_requests
                                    .retain(|req| req.family_id != fid);
                            }
                            if should_refresh {
                                this.refresh_active_scope(cx);
                                if this.state.current_screen == Screen::Settings
                                    && this.state.settings_subpage == SettingsSubpage::Family
                                {
                                    this.refresh_settings_family_members(cx);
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
            }));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = cx;
    }

    pub(crate) fn stop_realtime_listener(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(handle) = self._realtime_handle.take() {
                handle.disconnect();
            }
            self._realtime_task = None;
        }
    }

    pub(crate) fn mark_all_notifications_read_backend(&mut self, cx: &mut Context<Self>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if !self.state.is_authenticated {
                return;
            }
            let client = self.api.client.clone();
            let fut = self.api.run(async move {
                let _ = client.mark_all_notifications_read().await;
            });
            cx.spawn(async move |_, _| {
                fut.await;
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        let _ = cx;
    }
}
