//! Family leadership administration, notification preferences, and device session actions for `RootView`.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

use gpui_kit::Context;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::SyncStatus;
#[cfg(target_arch = "wasm32")]
use umuryango_core_domain::models::FamilyRole;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::models::{FamilyRole, RegisterDeviceRequest, UpdateFamilyRequest};
use uuid::Uuid;

use crate::RootView;
use crate::actions_auth_oauth::normalize_rw_phone_input;
#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::FamilyCacheRepository;

#[cfg(not(target_arch = "wasm32"))]
fn current_device_name_and_platform() -> (String, String) {
    let platform = if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
    .to_string();

    let host = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let name = match host {
        Some(h) => format!("Familion ({h})"),
        None => format!("Familion ({})", platform),
    };
    (name, platform)
}

impl RootView {
    pub fn select_settings_family(&mut self, family_id: Uuid, cx: &mut Context<Self>) {
        self.state.settings_family_id = Some(family_id);
        self.state.settings_inputs_dirty = true;
        self.refresh_settings_family_members(cx);
        cx.notify();
    }

    pub fn refresh_settings_family_members(&mut self, cx: &mut Context<Self>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(family_id) = self.default_settings_family_id() else {
                self.state.settings_family_members.clear();
                self.state.settings_family_join_requests.clear();
                return;
            };
            self.state.settings_family_id = Some(family_id);
            if let Some(ref db_arc) = self.db
                && let Ok(locked) = db_arc.lock()
            {
                let fam_repo = FamilyCacheRepository::new(&locked);
                let cached_members = fam_repo.list_family_members(family_id).unwrap_or_default();
                let cached_requests = fam_repo.list_join_requests(family_id).unwrap_or_default();
                if !cached_members.is_empty()
                    || self.state.sync_status == SyncStatus::Offline
                    || self.state.auth_token.is_none()
                {
                    self.state.settings_family_members = cached_members;
                    self.state.settings_family_join_requests = cached_requests;
                }
            }
            if self.state.sync_status == SyncStatus::Offline || self.state.auth_token.is_none() {
                cx.notify();
                return;
            }
            let client = self.api.client.clone();
            let fut = self.api.run(async move {
                let members_res = client.list_family_members(family_id).await;
                let requests_res = client.list_family_join_requests(family_id).await;
                (members_res, requests_res)
            });
            cx.spawn(async move |this, cx| {
                let (res, requests_res) = fut.await;
                let _ = this.update(cx, |this, cx| match res {
                    Ok(members) => {
                        let requests_ok = requests_res.is_ok();
                        let requests = requests_res.unwrap_or_default();
                        if let Some(ref db_arc) = this.db
                            && let Ok(locked) = db_arc.lock()
                        {
                            let fam_repo = FamilyCacheRepository::new(&locked);
                            let _ = fam_repo.replace_family_members(family_id, &members);
                            if requests_ok {
                                let _ = fam_repo.replace_join_requests(family_id, &requests);
                            }
                        }
                        if let Some(ref db_arc) = this.db {
                            let urls = crate::image_prefetch::collect_remote_avatar_urls(
                                None,
                                &members,
                                &requests,
                                &[],
                            );
                            if !urls.is_empty() {
                                let db_prefetch = Arc::clone(db_arc);
                                drop(this.api.run(async move {
                                    crate::image_prefetch::prefetch_urls_into_db(db_prefetch, urls)
                                        .await;
                                }));
                            }
                        }
                        if this.state.settings_family_id == Some(family_id) {
                            this.state.settings_family_members = members;
                            if requests_ok {
                                this.state.settings_family_join_requests = requests;
                            }
                            cx.notify();
                        }
                    }
                    Err(err) if err.is_unauthorized() => {
                        this.handle_session_expired(cx);
                    }
                    Err(err) if err.is_network_error() => {
                        this.state.sync_status = SyncStatus::Offline;
                        cx.notify();
                    }
                    Err(_) => {}
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        let _ = cx;
    }

    pub fn save_family_settings(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let Some(family_id) = self.default_settings_family_id() else {
            return;
        };
        let is_head = self
            .state
            .families
            .iter()
            .any(|f| f.id == family_id && f.role == FamilyRole::Head);
        if !is_head {
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.unauthorized_role"), true);
            cx.notify();
            return;
        }
        let name = self.state.settings_family_name_draft.trim().to_string();
        if name.is_empty() {
            self.state.set_toast(
                umuryango_i18n::t(locale, "onboarding.family_name_required"),
                true,
            );
            cx.notify();
            return;
        }
        let desc = self.state.settings_family_desc_draft.trim().to_string();
        let description = if desc.is_empty() { None } else { Some(desc) };

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();
            let client = self.api.client.clone();
            let req = UpdateFamilyRequest { name, description };
            let fut = self
                .api
                .run(async move { client.update_family(family_id, &req).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(updated) => {
                            if let Some(fam) =
                                this.state.families.iter_mut().find(|f| f.id == family_id)
                            {
                                fam.name = updated.name.clone();
                                fam.description = updated.description.clone();
                            }
                            if this.state.active_family_id == Some(family_id) {
                                this.state.active_family_name = Some(updated.name);
                            }
                            this.state.settings_inputs_dirty = true;
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "settings.family_updated"),
                                false,
                            );
                            this.refresh_active_scope(cx);
                        }
                        Err(err) => {
                            if err.is_unauthorized() {
                                this.handle_session_expired(cx);
                                return;
                            }
                            this.state.set_toast(err.user_message(locale), true);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = description;
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn invite_family_leader(&mut self, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let Some(family_id) = self.default_settings_family_id() else {
            return;
        };
        let is_head = self
            .state
            .families
            .iter()
            .any(|f| f.id == family_id && f.role == FamilyRole::Head);
        if !is_head {
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.unauthorized_role"), true);
            cx.notify();
            return;
        }
        let phone = match normalize_rw_phone_input(&self.state.settings_family_invite_phone) {
            Ok(p) => p,
            Err(key) => {
                self.state.set_toast(umuryango_i18n::t(locale, key), true);
                cx.notify();
                return;
            }
        };

        if self
            .state
            .settings_family_members
            .iter()
            .any(|m| m.phone == phone && m.is_active)
        {
            self.state
                .set_toast(umuryango_i18n::t(locale, "settings.already_member"), true);
            cx.notify();
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();
            let client = self.api.client.clone();
            let fut = self.api.run(async move {
                client
                    .invite_family_member(family_id, &phone, FamilyRole::Member)
                    .await
            });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(()) => {
                            this.state.settings_family_invite_phone.clear();
                            this.state.settings_inputs_dirty = true;
                            this.state
                                .set_toast(umuryango_i18n::t(locale, "members.invite_sent"), false);
                            this.refresh_settings_family_members(cx);
                        }
                        Err(err) => {
                            if err.is_unauthorized() {
                                this.handle_session_expired(cx);
                                return;
                            }
                            this.state.set_toast(err.user_message(locale), true);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn update_settings_member_role(
        &mut self,
        family_id: Uuid,
        member_id: Uuid,
        role: FamilyRole,
        cx: &mut Context<Self>,
    ) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let created_by = self
            .state
            .families
            .iter()
            .find(|f| f.id == family_id)
            .and_then(|f| f.created_by);
        if let Some(creator_id) = created_by
            && let Some(member) = self
                .state
                .settings_family_members
                .iter()
                .find(|m| m.id == member_id)
            && member.user_id == creator_id
            && role != FamilyRole::Head
        {
            self.state.set_toast(
                umuryango_i18n::t(locale, "errors.cannot_demote_family_creator"),
                true,
            );
            cx.notify();
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();
            let client = self.api.client.clone();
            let fut = self
                .api
                .run(async move { client.update_member_role(family_id, member_id, role).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(()) => {
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "members.role_updated"),
                                false,
                            );
                            this.refresh_settings_family_members(cx);
                            this.refresh_active_scope(cx);
                        }
                        Err(err) => {
                            if err.is_unauthorized() {
                                this.handle_session_expired(cx);
                                return;
                            }
                            this.state.set_toast(err.user_message(locale), true);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (family_id, member_id, role);
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn remove_settings_member(
        &mut self,
        family_id: Uuid,
        member_id: Uuid,
        cx: &mut Context<Self>,
    ) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        let created_by = self
            .state
            .families
            .iter()
            .find(|f| f.id == family_id)
            .and_then(|f| f.created_by);
        if let Some(creator_id) = created_by
            && let Some(member) = self
                .state
                .settings_family_members
                .iter()
                .find(|m| m.id == member_id)
            && member.user_id == creator_id
        {
            self.state.set_toast(
                umuryango_i18n::t(locale, "errors.cannot_remove_family_creator"),
                true,
            );
            cx.notify();
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();
            let client = self.api.client.clone();
            let fut = self
                .api
                .run(async move { client.remove_family_member(family_id, member_id).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(()) => {
                            this.state
                                .settings_family_members
                                .retain(|m| m.id != member_id);
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "settings.member_removed"),
                                false,
                            );
                            this.refresh_active_scope(cx);
                        }
                        Err(err) => {
                            if err.is_unauthorized() {
                                this.handle_session_expired(cx);
                                return;
                            }
                            this.state.set_toast(err.user_message(locale), true);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (family_id, member_id);
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn toggle_notification_pref(
        &mut self,
        key: &'static str,
        enabled: bool,
        cx: &mut Context<Self>,
    ) {
        match key {
            "phone_notifications_enabled" => {
                self.state.notification_prefs.phone_notifications_enabled = enabled;
            }
            "transaction_alerts" => self.state.notification_prefs.transaction_alerts = enabled,
            "loan_and_handover_reminders" | "reminders_enabled" => {
                self.state.notification_prefs.loan_and_handover_reminders = enabled;
                self.state.notification_prefs.reminders_enabled = enabled;
            }
            "hide_balances_on_lock_screen" => {
                self.state.notification_prefs.hide_balances_on_lock_screen = enabled;
            }
            "update_alerts" => self.state.notification_prefs.update_alerts = enabled,
            "sound_enabled" => self.state.notification_prefs.sound_enabled = enabled,
            _ => {}
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(ref db_arc) = self.db
            && let Ok(locked) = db_arc.lock()
        {
            self.state.save_settings_to_db(&locked);
        }
        match key {
            "phone_notifications_enabled" => {
                if enabled {
                    self.sync_android_notifications_after_auth(cx);
                } else {
                    self.unregister_android_fcm_token(cx);
                }
            }
            "reminders_enabled" | "loan_and_handover_reminders" => {
                self.sync_android_local_reminders();
            }
            "hide_balances_on_lock_screen" => {
                self.sync_android_fcm_token_to_server(cx);
            }
            _ => {}
        }
        cx.notify();
    }

    pub fn register_current_device(&mut self, cx: &mut Context<Self>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if !self.state.is_authenticated
                || self.state.auth_token.is_none()
                || self.state.sync_status == SyncStatus::Offline
            {
                return;
            }
            let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
            let fingerprint = self.state.ensure_device_fingerprint(db_lock.as_deref());
            drop(db_lock);

            let (device_name, platform) = current_device_name_and_platform();
            let req = RegisterDeviceRequest {
                device_fingerprint: fingerprint,
                device_name,
                platform,
                app_version: env!("CARGO_PKG_VERSION").to_string(),
            };
            let client = self.api.client.clone();
            let fut = self
                .api
                .run(async move { client.register_device(&req).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                if let Ok(device) = res {
                    let _ = this.update(cx, |this, cx| {
                        if let Some(slot) = this
                            .state
                            .user_devices
                            .iter_mut()
                            .find(|d| d.id == device.id)
                        {
                            *slot = device;
                        } else {
                            this.state.user_devices.insert(0, device);
                        }
                        cx.notify();
                    });
                }
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        let _ = cx;
    }

    pub fn refresh_devices(&mut self, cx: &mut Context<Self>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if !self.state.is_authenticated
                || self.state.auth_token.is_none()
                || self.state.sync_status == SyncStatus::Offline
            {
                return;
            }
            let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
            let fp = self.state.ensure_device_fingerprint(db_lock.as_deref());
            drop(db_lock);

            let locale = self.state.locale;
            let client = self.api.client.clone();
            let fut = self
                .api
                .run(async move { client.list_devices(Some(&fp)).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    match res {
                        Ok(devices) => this.state.user_devices = devices,
                        Err(err) => {
                            if err.is_unauthorized() {
                                this.handle_session_expired(cx);
                                return;
                            }
                            if err.is_network_error() {
                                this.state.sync_status = SyncStatus::Offline;
                            } else {
                                this.state.set_toast(err.user_message(locale), true);
                            }
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        let _ = cx;
    }

    pub fn revoke_device(&mut self, device_id: Uuid, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let locale = self.state.locale;
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state.is_busy = true;
            cx.notify();
            let client = self.api.client.clone();
            let fut = self
                .api
                .run(async move { client.revoke_device(device_id).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(()) => {
                            this.state.user_devices.retain(|d| d.id != device_id);
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "settings.device_revoked"),
                                false,
                            );
                        }
                        Err(err) => {
                            if err.is_unauthorized() {
                                this.handle_session_expired(cx);
                                return;
                            }
                            this.state.set_toast(err.user_message(locale), true);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = device_id;
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }
}
