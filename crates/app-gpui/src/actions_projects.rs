//! Actions for the unified Projects planning board (`Screen::Projects`):
//! filtering, creating Savings Projects / Events / To-Do Tasks, allocating funds,
//! and toggling completion checkboxes with SQLite cache + PostgreSQL sync.

use std::str::FromStr;

use chrono::NaiveDate;
#[cfg(not(target_arch = "wasm32"))]
use chrono::Utc;
use gpui_kit::{Context, Window};
use rust_decimal::Decimal;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::SyncStatus;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_core_domain::models::Project;
use umuryango_core_domain::models::{
    ProjectItemKind, ProjectStatus, TimeMeridiem, convert_hour_between_formats,
    parse_formatted_hour_minute_inputs,
};
use uuid::Uuid;

use crate::RootView;
#[cfg(not(target_arch = "wasm32"))]
use crate::db_facade::{ProjectRepository, SyncMutation, SyncQueueRepository};
use crate::state::ProjectsFilter;
#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::CreateProjectRequest;

impl RootView {
    pub fn set_projects_filter(&mut self, filter: ProjectsFilter, cx: &mut Context<Self>) {
        if self.state.projects_filter == filter {
            return;
        }
        self.state.projects_filter = filter;
        cx.notify();
    }

    pub fn set_project_modal_kind(
        &mut self,
        kind: ProjectItemKind,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.entity_form.project_kind = kind;
        self.state.entity_form.project_connect_savings = matches!(kind, ProjectItemKind::Savings);
        self.state.entity_form.project_date_picker_open = false;
        cx.notify();
    }

    pub fn set_project_modal_date(&mut self, iso_date: &str, cx: &mut Context<Self>) {
        self.state.entity_form.date_text = iso_date.to_string();
        self.state.entity_form.project_date_picker_open = false;
        cx.notify();
    }

    pub fn set_project_time_format(
        &mut self,
        use_12h: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.entity_form.task_time_use_12h == use_12h {
            return;
        }
        let (converted_hour, converted_period) = convert_hour_between_formats(
            &self.state.entity_form.task_hour_text,
            use_12h,
            self.state.entity_form.task_time_period,
        );
        self.state.entity_form.task_time_use_12h = use_12h;
        self.state.entity_form.task_time_period = converted_period;
        self.state.entity_form.task_hour_text = converted_hour.clone();
        self.entity_modal_inputs
            .task_hour
            .update(cx, |input, cx| input.set_value(converted_hour, window, cx));
        cx.notify();
    }

    pub fn set_project_time_period(&mut self, period: TimeMeridiem, cx: &mut Context<Self>) {
        if self.state.entity_form.task_time_period == period {
            return;
        }
        self.state.entity_form.task_time_period = period;
        cx.notify();
    }

    pub fn toggle_project_task_completion(&mut self, project_id: Uuid, cx: &mut Context<Self>) {
        let locale = self.state.locale;
        let Some(pos) = self.state.projects.iter().position(|p| p.id == project_id) else {
            return;
        };

        let prev_completed = self.state.projects[pos].is_completed;
        let prev_status = self.state.projects[pos].status;
        let next_completed = !prev_completed;

        self.state.projects[pos].is_completed = next_completed;
        self.state.projects[pos].status = if next_completed {
            ProjectStatus::Completed
        } else if self.state.projects[pos].allocated_amount > Decimal::ZERO {
            ProjectStatus::InProgress
        } else {
            ProjectStatus::Planning
        };

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let repo = ProjectRepository::new(&db_lock);
            let _ = repo.set_project_completed(project_id, next_completed);
            if self.state.auth_token.is_none() || self.state.sync_status == SyncStatus::Offline {
                let queue = SyncQueueRepository::new(&db_lock);
                let _ = queue.enqueue(&SyncMutation::ToggleProjectComplete {
                    project_id,
                    is_completed: Some(next_completed),
                });
                if let Ok(st) = queue.sync_status(false) {
                    self.state.sync_status = st;
                }
            }
        }

        self.sync_android_local_reminders();
        let toast_key = if next_completed {
            "projects.task_completed_toast"
        } else {
            "projects.task_reopened_toast"
        };
        self.state
            .set_toast(umuryango_i18n::t(locale, toast_key), false);
        cx.notify();

        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.state.auth_token.is_none() || self.state.sync_status == SyncStatus::Offline {
                return;
            }
            let client = self.api.client.clone();
            let fut = self.api.run(async move {
                client
                    .toggle_project_complete(project_id, Some(next_completed))
                    .await
            });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| match res {
                    Ok(updated) => {
                        if let Some(slot) =
                            this.state.projects.iter_mut().find(|p| p.id == updated.id)
                        {
                            *slot = updated.clone();
                        }
                        if let Some(db_lock) = this.db.as_ref().and_then(|d| d.lock().ok()) {
                            let repo = ProjectRepository::new(&db_lock);
                            let _ = repo.save_project(&updated);
                        }
                        cx.notify();
                    }
                    Err(err) => {
                        if err.is_unauthorized() {
                            this.handle_session_expired(cx);
                            return;
                        }
                        if err.is_network_error() {
                            if let Some(db_lock) = this.db.as_ref().and_then(|d| d.lock().ok()) {
                                let queue = SyncQueueRepository::new(&db_lock);
                                let _ = queue.enqueue(&SyncMutation::ToggleProjectComplete {
                                    project_id,
                                    is_completed: Some(next_completed),
                                });
                            }
                            this.state.sync_status = SyncStatus::Offline;
                            cx.notify();
                            return;
                        }
                        if let Some(slot) =
                            this.state.projects.iter_mut().find(|p| p.id == project_id)
                        {
                            slot.is_completed = prev_completed;
                            slot.status = prev_status;
                        }
                        if let Some(db_lock) = this.db.as_ref().and_then(|d| d.lock().ok()) {
                            let repo = ProjectRepository::new(&db_lock);
                            let _ = repo.set_project_completed(project_id, prev_completed);
                        }
                        this.state.set_toast(err.user_message(locale), true);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (prev_completed, prev_status);
    }

    pub fn submit_create_project_modal(&mut self, cx: &mut Context<Self>) {
        let locale = self.state.locale;
        let form = self.state.entity_form.clone();
        let scope = self.state.active_scope;

        let name = form.primary_text.trim().to_string();
        if name.is_empty() {
            self.state
                .set_toast(umuryango_i18n::t(locale, "projects.name_required"), true);
            cx.notify();
            return;
        }

        let target_end_date = if form.date_text.trim().is_empty() {
            None
        } else {
            match NaiveDate::parse_from_str(form.date_text.trim(), "%Y-%m-%d") {
                Ok(parsed) => Some(parsed),
                Err(_) => {
                    self.state.set_toast(
                        umuryango_i18n::t(locale, "errors.invalid_date_format"),
                        true,
                    );
                    cx.notify();
                    return;
                }
            }
        };

        let item_kind = form.project_kind;
        let target_time = if item_kind == ProjectItemKind::Task {
            match parse_formatted_hour_minute_inputs(
                &form.task_hour_text,
                &form.task_minute_text,
                form.task_time_use_12h,
                form.task_time_period,
            ) {
                Ok(t_opt) => t_opt,
                Err(_) => {
                    self.state.set_toast(
                        umuryango_i18n::t(locale, "errors.invalid_time_format"),
                        true,
                    );
                    cx.notify();
                    return;
                }
            }
        } else {
            None
        };

        let connect_to_savings = match item_kind {
            ProjectItemKind::Savings => true,
            ProjectItemKind::Event => form.project_connect_savings,
            ProjectItemKind::Task => false,
        };

        let target_amount = if connect_to_savings {
            match parse_positive_decimal(&form.amount_text) {
                Some(amt) => amt,
                None => {
                    self.state.set_toast(
                        umuryango_i18n::t(locale, "errors.target_amount_positive"),
                        true,
                    );
                    cx.notify();
                    return;
                }
            }
        } else {
            Decimal::ZERO
        };

        let linked_wallet_id = if connect_to_savings {
            form.project_wallet_id
                .filter(|wid| self.state.wallets.iter().any(|w| w.id == *wid))
        } else {
            None
        };
        let assigned_to = if scope.is_family() {
            form.project_assigned_to
                .filter(|uid| self.state.family_members.iter().any(|m| m.user_id == *uid))
        } else {
            None
        };
        let description = {
            let trimmed = form.secondary_text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            let now = Utc::now();
            let draft_project = Project {
                id: Uuid::new_v4(),
                scope,
                name: name.clone(),
                description: description.clone(),
                item_kind,
                connect_to_savings,
                linked_wallet_id,
                assigned_to,
                is_completed: false,
                target_amount,
                allocated_amount: Decimal::ZERO,
                status: ProjectStatus::Planning,
                start_date: None,
                target_end_date,
                target_time: target_time.clone(),
                created_by: self.state.user_id,
                created_at: now,
                updated_at: now,
            };

            if self.state.auth_token.is_none() || self.state.sync_status == SyncStatus::Offline {
                self.apply_create_project_offline(draft_project, cx);
                return;
            }

            let req = CreateProjectRequest {
                scope: scope.as_str().to_string(),
                family_id: scope.family_id(),
                item_kind,
                connect_to_savings,
                linked_wallet_id,
                assigned_to,
                name,
                description,
                target_amount,
                start_date: None,
                target_end_date,
                target_time,
            };
            let client = self.api.client.clone();
            self.state.is_busy = true;
            cx.notify();

            let fut = self
                .api
                .run(async move { client.create_project(&req).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(created) => {
                            if let Some(slot) =
                                this.state.projects.iter_mut().find(|p| p.id == created.id)
                            {
                                *slot = created.clone();
                            } else {
                                this.state.projects.insert(0, created.clone());
                            }
                            if let Some(db_lock) = this.db.as_ref().and_then(|d| d.lock().ok()) {
                                let repo = ProjectRepository::new(&db_lock);
                                let _ = repo.save_project(&created);
                            }
                            this.sync_android_local_reminders();
                            this.state.active_modal = None;
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "projects.project_created"),
                                false,
                            );
                            cx.notify();
                            this.refresh_active_scope(cx);
                        }
                        Err(err) => {
                            if err.is_unauthorized() {
                                this.handle_session_expired(cx);
                                return;
                            }
                            if err.is_network_error() {
                                this.state.sync_status = SyncStatus::Offline;
                                this.apply_create_project_offline(draft_project, cx);
                                return;
                            }
                            this.state.set_toast(err.user_message(locale), true);
                            cx.notify();
                        }
                    }
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (
                target_end_date,
                target_time,
                target_amount,
                linked_wallet_id,
                assigned_to,
                description,
            );
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    pub fn submit_allocate_project_modal(&mut self, project_id: Uuid, cx: &mut Context<Self>) {
        let locale = self.state.locale;
        let Some(amount) = parse_positive_decimal(&self.state.entity_form.amount_text) else {
            self.state.set_toast(
                umuryango_i18n::t(locale, "errors.allocation_amount_positive"),
                true,
            );
            cx.notify();
            return;
        };

        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.state.auth_token.is_none() || self.state.sync_status == SyncStatus::Offline {
                self.apply_allocate_project_offline(project_id, amount, cx);
                return;
            }

            let client = self.api.client.clone();
            self.state.is_busy = true;
            cx.notify();

            let fut = self
                .api
                .run(async move { client.allocate_project(project_id, amount).await });
            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    this.state.is_busy = false;
                    match res {
                        Ok(updated) => {
                            if let Some(slot) =
                                this.state.projects.iter_mut().find(|p| p.id == updated.id)
                            {
                                *slot = updated.clone();
                            } else {
                                this.state.projects.insert(0, updated.clone());
                            }
                            if let Some(db_lock) = this.db.as_ref().and_then(|d| d.lock().ok()) {
                                let repo = ProjectRepository::new(&db_lock);
                                let _ = repo.save_project(&updated);
                            }
                            this.state.active_modal = None;
                            this.state.set_toast(
                                umuryango_i18n::t(locale, "projects.funds_allocated_toast"),
                                false,
                            );
                            cx.notify();
                            this.refresh_active_scope(cx);
                        }
                        Err(err) => {
                            if err.is_unauthorized() {
                                this.handle_session_expired(cx);
                                return;
                            }
                            if err.is_network_error() {
                                this.state.sync_status = SyncStatus::Offline;
                                this.apply_allocate_project_offline(project_id, amount, cx);
                                return;
                            }
                            this.state.set_toast(err.user_message(locale), true);
                            cx.notify();
                        }
                    }
                });
            })
            .detach();
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (project_id, amount);
            self.state
                .set_toast(umuryango_i18n::t(locale, "errors.network_offline"), true);
            cx.notify();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn apply_create_project_offline(&mut self, project: Project, cx: &mut Context<Self>) {
        let locale = self.state.locale;
        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            let repo = ProjectRepository::new(&db_lock);
            let _ = repo.save_project(&project);
            let queue = SyncQueueRepository::new(&db_lock);
            let _ = queue.enqueue(&SyncMutation::CreateProject {
                local_project_id: project.id,
                scope: project.scope.as_str().to_string(),
                family_id: project.scope.family_id(),
                item_kind: project.item_kind,
                connect_to_savings: project.connect_to_savings,
                linked_wallet_id: project.linked_wallet_id,
                assigned_to: project.assigned_to,
                name: project.name.clone(),
                description: project.description.clone(),
                target_amount: project.target_amount,
                start_date: project.start_date,
                target_end_date: project.target_end_date,
                target_time: project.target_time.clone(),
            });
            if let Ok(st) = queue.sync_status(false) {
                self.state.sync_status = st;
            }
        }
        if let Some(slot) = self.state.projects.iter_mut().find(|p| p.id == project.id) {
            *slot = project;
        } else {
            self.state.projects.insert(0, project);
        }
        self.sync_android_local_reminders();
        self.state.active_modal = None;
        self.state
            .set_toast(umuryango_i18n::t(locale, "projects.project_created"), false);
        cx.notify();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn apply_allocate_project_offline(
        &mut self,
        project_id: Uuid,
        amount: Decimal,
        cx: &mut Context<Self>,
    ) {
        let locale = self.state.locale;
        let updated_project = if let Some(p) =
            self.state.projects.iter_mut().find(|p| p.id == project_id)
        {
            let new_allocated = p.allocated_amount + amount;
            let is_completed = p.target_amount > Decimal::ZERO && new_allocated >= p.target_amount;
            p.allocated_amount = new_allocated;
            p.is_completed = is_completed;
            p.status = if is_completed {
                ProjectStatus::Completed
            } else {
                ProjectStatus::InProgress
            };
            p.updated_at = Utc::now();
            Some(p.clone())
        } else {
            None
        };

        if let Some(db_lock) = self.db.as_ref().and_then(|d| d.lock().ok()) {
            if let Some(ref updated) = updated_project {
                let repo = ProjectRepository::new(&db_lock);
                let _ = repo.save_project(updated);
            }
            let queue = SyncQueueRepository::new(&db_lock);
            let _ = queue.enqueue(&SyncMutation::AllocateProject { project_id, amount });
            if let Ok(st) = queue.sync_status(false) {
                self.state.sync_status = st;
            }
        }
        self.state.active_modal = None;
        self.state.set_toast(
            umuryango_i18n::t(locale, "projects.funds_allocated_toast"),
            false,
        );
        cx.notify();
    }
}

fn parse_positive_decimal(raw: &str) -> Option<Decimal> {
    let cleaned = raw.trim().replace([',', ' '], "");
    let dec = Decimal::from_str(&cleaned).ok()?;
    if dec > Decimal::ZERO { Some(dec) } else { None }
}
