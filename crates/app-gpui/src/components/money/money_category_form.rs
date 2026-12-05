//! Money category creation & update dialog (`Income` vs `Expense` radio + category name input)
//! composed from `common` primitives (`AlertDialog`, `RadioGroupContainer`, `text_field`, `Button`)
//! and persisted to both local SQLite (`money_categories` + `sync_queue`) and PostgreSQL.

use chrono::Utc;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext, Context, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, Styled,
    Subscription, Window, div, px,
};
use umuryango_core_domain::models::{CategoryKind, MoneyCategory};
use umuryango_i18n::{Locale, t, t_args};
use uuid::Uuid;

#[cfg(not(target_arch = "wasm32"))]
use umuryango_api_client::{CreateCategoryRequest, UpdateCategoryRequest};

use crate::RootView;
use crate::common::{
    AlertDialog, AlertDialogAction, AlertDialogCancel, AlertDialogContent, AlertDialogFooter,
    AlertDialogHeader, AlertDialogTitle, AlertDialogTrigger, Button, ButtonSize, Field, Label,
    RadioGroupContainer, RadioGroupItem, text_field,
};
use crate::components::icon::AppIcon;
use crate::components::quick_entry::QuickEntryMode;
use crate::state::AppState;
use crate::theme::SemanticTheme;

/// Managed text input entity for [`MoneyCategoryForm`].
pub struct MoneyCategoryInputs {
    pub name: Entity<InputState>,
    _subscription: Subscription,
}

impl MoneyCategoryInputs {
    pub fn new(locale: Locale, window: &mut Window, cx: &mut Context<RootView>) -> Self {
        let placeholder = t(locale, "categories.name_placeholder");
        let name = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));

        let subscription = cx.subscribe(&name, |this, input, event: &InputEvent, cx| match event {
            InputEvent::Change => {
                this.state.category_form_name = input.read(cx).value().to_string();
            }
            InputEvent::PressEnter { .. } => {
                this.submit_money_category(cx);
            }
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
        });

        Self {
            name,
            _subscription: subscription,
        }
    }

    pub fn reset_and_focus(&self, locale: Locale, window: &mut Window, cx: &mut Context<RootView>) {
        self.set_name_and_focus("", locale, window, cx);
    }

    pub fn set_name_and_focus(
        &self,
        value: &str,
        locale: Locale,
        window: &mut Window,
        cx: &mut Context<RootView>,
    ) {
        let placeholder = t(locale, "categories.name_placeholder");
        let text = value.to_string();
        self.name.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
            input.set_value(text, window, cx);
            input.focus(window, cx);
        });
    }

    pub fn clear(&self, window: &mut Window, cx: &mut Context<RootView>) {
        self.name
            .update(cx, |input, cx| input.set_value("", window, cx));
    }
}

pub struct MoneyCategoryForm;

impl MoneyCategoryForm {
    pub fn render(
        id: impl Into<ElementId>,
        default_kind: CategoryKind,
        state: &AppState,
        inputs: &MoneyCategoryInputs,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        Self::render_inner(id, default_kind, state, inputs, true, theme, cx)
    }

    /// Renders only the floating `AlertDialog` without a visible trigger button
    /// (e.g. triggered programmatically from the Quick Entry category dropdown).
    pub fn render_dialog_only(
        id: impl Into<ElementId>,
        default_kind: CategoryKind,
        state: &AppState,
        inputs: &MoneyCategoryInputs,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        Self::render_inner(id, default_kind, state, inputs, false, theme, cx)
    }

    fn render_inner(
        id: impl Into<ElementId>,
        default_kind: CategoryKind,
        state: &AppState,
        inputs: &MoneyCategoryInputs,
        with_trigger: bool,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let elem_id: ElementId = id.into();
        let dialog_key = format!("{elem_id}");
        let is_open = state.active_category_dialog.as_deref() == Some(dialog_key.as_str());
        let is_editing = is_open && state.editing_category_id.is_some();
        let locale = state.locale;

        let is_income = state.category_form_kind == CategoryKind::Income;
        let selected_radio_idx = if is_income { 0usize } else { 1usize };

        let view_open = cx.entity().clone();
        let dialog_key_for_open = dialog_key.clone();
        let view_radio = cx.entity().clone();
        let view_cancel = cx.entity().clone();
        let view_save = cx.entity().clone();

        let dialog_title = if is_editing {
            t(locale, "categories.edit_dialog_title")
        } else {
            t(locale, "categories.dialog_title")
        };

        let save_btn_label = if state.is_busy {
            t(locale, "common.loading")
        } else if is_editing {
            t(locale, "categories.update_action")
        } else {
            t(locale, "common.save")
        };

        let content = AlertDialogContent::new(format!("{dialog_key}-content"))
            .theme(theme)
            .child(AlertDialogHeader::new().child(AlertDialogTitle::new(dialog_title).theme(theme)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(px(16.0))
                    // 1. Radio input: Income or Expense
                    .child(
                        Field::new()
                            .gap(px(8.0))
                            .theme(theme)
                            .child(Label::new(t(locale, "categories.type_label")).theme(theme))
                            .child(
                                RadioGroupContainer::horizontal(format!("{dialog_key}-kind-radio"))
                                    .gap(px(10.0))
                                    .selected_index(Some(selected_radio_idx))
                                    .item(
                                        RadioGroupItem::new(format!("{dialog_key}-kind-income"))
                                            .label(t(locale, "categories.income"))
                                            .primary_accent(true)
                                            .flex_1()
                                            .min_w(px(168.0))
                                            .px(px(12.0))
                                            .py(px(10.0))
                                            .border_1()
                                            .border_color(if is_income {
                                                theme.primary
                                            } else {
                                                theme.border_subtle
                                            })
                                            .bg(if is_income {
                                                theme.primary.opacity(0.10)
                                            } else {
                                                theme.bg_canvas
                                            }),
                                    )
                                    .item(
                                        RadioGroupItem::new(format!("{dialog_key}-kind-expense"))
                                            .label(t(locale, "categories.expense"))
                                            .primary_accent(true)
                                            .flex_1()
                                            .min_w(px(168.0))
                                            .px(px(12.0))
                                            .py(px(10.0))
                                            .border_1()
                                            .border_color(if !is_income {
                                                theme.primary
                                            } else {
                                                theme.border_subtle
                                            })
                                            .bg(if !is_income {
                                                theme.primary.opacity(0.10)
                                            } else {
                                                theme.bg_canvas
                                            }),
                                    )
                                    .theme(theme)
                                    .on_change(move |idx, _window, cx| {
                                        let kind = if *idx == 0 {
                                            CategoryKind::Income
                                        } else {
                                            CategoryKind::Expense
                                        };
                                        view_radio.update(cx, |this, cx| {
                                            this.state.category_form_kind = kind;
                                            cx.notify();
                                        });
                                    }),
                            ),
                    )
                    // 2. Category Name text input
                    .child(text_field(
                        "money-category-name-input",
                        t(locale, "categories.name_label"),
                        &inputs.name,
                        theme,
                    )),
            )
            .child(
                AlertDialogFooter::new()
                    .child(
                        AlertDialogCancel::new(
                            format!("{dialog_key}-cancel"),
                            t(locale, "common.cancel"),
                        )
                        .theme(theme)
                        .on_click(move |_, window, cx| {
                            view_cancel.update(cx, |this, cx| {
                                this.close_money_category_dialog(Some(window), cx);
                            });
                        }),
                    )
                    .child(
                        AlertDialogAction::new(format!("{dialog_key}-save"), save_btn_label)
                            .loading(state.is_busy)
                            .theme(theme)
                            .on_click(move |_, window, cx| {
                                view_save.update(cx, |this, cx| {
                                    this.submit_money_category_with_window(window, cx);
                                });
                            }),
                    ),
            );

        let mut dialog = AlertDialog::new(format!("{dialog_key}-dialog"))
            .open(is_open)
            .dismiss_on_backdrop(true)
            .on_open_change(move |next_open, window, cx| {
                let key = dialog_key_for_open.clone();
                view_open.update(cx, |this, cx| {
                    if *next_open {
                        this.open_money_category_dialog(key, default_kind, window, cx);
                    } else {
                        this.close_money_category_dialog(Some(window), cx);
                    }
                });
            })
            .content(content);

        if with_trigger {
            let trigger = AlertDialogTrigger::new(format!("{dialog_key}-trigger")).child(
                Button::new(format!("{dialog_key}-btn"))
                    .outline()
                    .size(ButtonSize::Sm)
                    .icon_start(AppIcon::Add)
                    .label(t(locale, "money_page.add_category_btn"))
                    .theme(theme),
            );
            dialog = dialog.trigger(trigger);
        }

        div().id(elem_id).child(dialog)
    }

    /// Validates category inputs and builds a [`MoneyCategory`] ready for database persistence
    /// (supports both creating a new category and updating `state.editing_category_id`).
    pub fn build_category(state: &AppState, raw_name: &str) -> Result<MoneyCategory, String> {
        let trimmed = raw_name.trim();
        if trimmed.is_empty() {
            return Err(t(state.locale, "categories.name_required"));
        }

        let editing_id = state.editing_category_id;
        let existing_cat = editing_id.and_then(|cid| state.categories.iter().find(|c| c.id == cid));
        if let Some(existing) = existing_cat
            && !state.is_own_category(existing)
        {
            return Err(t(state.locale, "categories.only_own_category_error"));
        }

        let kind = state.category_form_kind;
        let is_duplicate = state.categories.iter().any(|c| {
            Some(c.id) != editing_id
                && c.kind == kind
                && c.name.trim().eq_ignore_ascii_case(trimmed)
        });
        if is_duplicate {
            return Err(t_args(
                state.locale,
                "categories.duplicate_error",
                &[("name", trimmed)],
            ));
        }

        if let Some(existing) = existing_cat {
            Ok(MoneyCategory {
                id: existing.id,
                scope: existing.scope,
                kind,
                name: trimmed.to_string(),
                created_by: existing.created_by.or(Some(state.user_id)),
                is_active: existing.is_active,
                created_at: existing.created_at,
            })
        } else {
            Ok(MoneyCategory {
                id: Uuid::new_v4(),
                scope: state.active_scope,
                kind,
                name: trimmed.to_string(),
                created_by: Some(state.user_id),
                is_active: true,
                created_at: Utc::now(),
            })
        }
    }
}

impl RootView {
    pub fn open_money_category_dialog(
        &mut self,
        dialog_key: String,
        default_kind: CategoryKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state.editing_category_id = None;
        self.state.active_category_dialog = Some(dialog_key);
        self.state.category_form_kind = default_kind;
        self.state.category_form_name.clear();
        self.money_category_inputs
            .reset_and_focus(self.state.locale, window, cx);
        cx.notify();
    }

    pub fn open_edit_money_category_dialog(
        &mut self,
        category_id: Uuid,
        dialog_key: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cat) = self
            .state
            .categories
            .iter()
            .find(|c| c.id == category_id)
            .cloned()
        else {
            return;
        };

        if !self.state.is_own_category(&cat) {
            self.state.set_toast(
                t(self.state.locale, "categories.only_own_category_error"),
                true,
            );
            cx.notify();
            return;
        }

        self.state.editing_category_id = Some(cat.id);
        self.state.active_category_dialog = Some(dialog_key);
        self.state.category_form_kind = cat.kind;
        self.state.category_form_name = cat.name.clone();
        self.money_category_inputs
            .set_name_and_focus(&cat.name, self.state.locale, window, cx);
        cx.notify();
    }

    pub fn close_money_category_dialog(
        &mut self,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        self.state.editing_category_id = None;
        self.state.active_category_dialog = None;
        self.state.category_form_name.clear();
        if let Some(win) = window {
            self.money_category_inputs.clear(win, cx);
        }
        cx.notify();
    }

    pub fn open_quick_entry_for_category(
        &mut self,
        kind: CategoryKind,
        category_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_quick_entry(window, cx);
        self.quick_entry_form.locked_mode = true;
        self.quick_entry_form.mode = match kind {
            CategoryKind::Income => QuickEntryMode::Income,
            CategoryKind::Expense => QuickEntryMode::Expense,
        };
        self.quick_entry_form.category = category_name;
        cx.notify();
    }

    pub fn submit_money_category_with_window(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.persist_money_category(cx) {
            self.money_category_inputs.clear(window, cx);
        }
    }

    pub fn submit_money_category(&mut self, cx: &mut Context<Self>) {
        let _ = self.persist_money_category(cx);
    }

    fn persist_money_category(&mut self, cx: &mut Context<Self>) -> bool {
        if self.state.is_busy {
            return false;
        }

        let is_editing = self.state.editing_category_id.is_some();
        let previous_name = self
            .state
            .editing_category_id
            .and_then(|cid| self.state.categories.iter().find(|c| c.id == cid))
            .map(|c| c.name.clone());

        let raw_name = self.state.category_form_name.clone();
        let category = match MoneyCategoryForm::build_category(&self.state, &raw_name) {
            Ok(cat) => cat,
            Err(err_msg) => {
                self.state.set_toast(err_msg, true);
                cx.notify();
                return false;
            }
        };

        let locale = self.state.locale;
        let saved_name = category.name.clone();
        let saved_kind = category.kind;
        let has_online_session = self.state.auth_token.is_some();

        if is_editing {
            {
                let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
                self.state.update_money_category_local(
                    category.clone(),
                    previous_name.as_deref(),
                    db_lock.as_deref(),
                    !has_online_session,
                );
            }

            let toast_msg = t_args(locale, "categories.updated_toast", &[("name", &saved_name)]);
            self.state.editing_category_id = None;
            self.state.active_category_dialog = None;
            self.state.category_form_name.clear();
            self.state.set_toast(toast_msg, false);
            cx.notify();

            #[cfg(not(target_arch = "wasm32"))]
            if has_online_session {
                self.sync_category_update_remote(category, cx);
            }
            return true;
        }

        // Create flow
        {
            let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
            self.state.save_money_category_local(
                category.clone(),
                db_lock.as_deref(),
                !has_online_session,
            );
        }

        self.quick_entry_form.category = saved_name.clone();
        if self.state.show_quick_entry && self.quick_entry_form.mode != QuickEntryMode::Handover {
            self.quick_entry_form.mode = match saved_kind {
                CategoryKind::Income => QuickEntryMode::Income,
                CategoryKind::Expense => QuickEntryMode::Expense,
            };
        }

        let toast_msg = t_args(locale, "categories.saved_toast", &[("name", &saved_name)]);

        self.state.editing_category_id = None;
        self.state.active_category_dialog = None;
        self.state.category_form_name.clear();
        self.state.set_toast(toast_msg, false);
        cx.notify();

        #[cfg(not(target_arch = "wasm32"))]
        if has_online_session {
            let client = self.api.client.clone();
            let scope = self.state.active_scope;
            let req = CreateCategoryRequest {
                scope: scope.as_str().to_string(),
                family_id: scope.family_id(),
                kind: category.kind,
                name: category.name.clone(),
                idempotency_key: Some(category.id),
            };
            let fut = self
                .api
                .run(async move { client.create_category(&req).await });
            let fallback_cat = category;

            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    match res {
                        Ok(remote_cat) => {
                            let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                            this.state.save_money_category_local(
                                remote_cat,
                                db_lock.as_deref(),
                                false,
                            );
                        }
                        Err(err) if err.is_network_error() => {
                            let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                            this.state.save_money_category_local(
                                fallback_cat,
                                db_lock.as_deref(),
                                true,
                            );
                        }
                        Err(err) => {
                            this.state
                                .set_toast(err.user_message(this.state.locale), true);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }

        true
    }

    pub fn toggle_money_category_active(&mut self, category_id: Uuid, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let Some(mut cat) = self
            .state
            .categories
            .iter()
            .find(|c| c.id == category_id)
            .cloned()
        else {
            return;
        };

        let locale = self.state.locale;
        if !self.state.is_own_category(&cat) {
            self.state
                .set_toast(t(locale, "categories.only_own_category_error"), true);
            cx.notify();
            return;
        }

        cat.is_active = !cat.is_active;
        let has_online_session = self.state.auth_token.is_some();

        {
            let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
            self.state.update_money_category_local(
                cat.clone(),
                None,
                db_lock.as_deref(),
                !has_online_session,
            );
        }

        let toast_key = if cat.is_active {
            "categories.enabled_toast"
        } else {
            "categories.disabled_toast"
        };
        let msg = t_args(locale, toast_key, &[("name", &cat.name)]);
        self.state.set_toast(msg, false);
        cx.notify();

        #[cfg(not(target_arch = "wasm32"))]
        if has_online_session {
            self.sync_category_update_remote(cat, cx);
        }
    }

    pub fn delete_money_category(&mut self, category_id: Uuid, cx: &mut Context<Self>) {
        if self.state.is_busy {
            return;
        }
        let Some(cat) = self
            .state
            .categories
            .iter()
            .find(|c| c.id == category_id)
            .cloned()
        else {
            return;
        };

        let locale = self.state.locale;
        if !self.state.is_own_category(&cat) {
            self.state
                .set_toast(t(locale, "categories.only_own_category_error"), true);
            cx.notify();
            return;
        }

        let has_relationship = self
            .state
            .transactions
            .iter()
            .any(|tx| tx.category.trim().eq_ignore_ascii_case(cat.name.trim()));
        if has_relationship {
            let msg = t_args(
                locale,
                "categories.cannot_delete_in_use",
                &[("name", &cat.name)],
            );
            self.state.set_toast(msg, true);
            cx.notify();
            return;
        }

        let has_online_session = self.state.auth_token.is_some();
        {
            let db_lock = self.db.as_ref().and_then(|d| d.lock().ok());
            self.state.delete_money_category_local(
                category_id,
                db_lock.as_deref(),
                !has_online_session,
            );
        }

        let msg = t_args(locale, "categories.deleted_toast", &[("name", &cat.name)]);
        self.state.set_toast(msg, false);
        cx.notify();

        #[cfg(not(target_arch = "wasm32"))]
        if has_online_session {
            let client = self.api.client.clone();
            let fut = self
                .api
                .run(async move { client.delete_category(category_id).await });
            let backup_cat = cat;

            cx.spawn(async move |this, cx| {
                let res = fut.await;
                let _ = this.update(cx, |this, cx| {
                    match res {
                        Ok(()) => {}
                        Err(err) if err.is_network_error() => {
                            let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                            this.state.delete_money_category_local(
                                category_id,
                                db_lock.as_deref(),
                                true,
                            );
                        }
                        Err(err) => {
                            let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                            this.state.save_money_category_local(
                                backup_cat,
                                db_lock.as_deref(),
                                false,
                            );
                            this.state
                                .set_toast(err.user_message(this.state.locale), true);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn sync_category_update_remote(&self, category: MoneyCategory, cx: &mut Context<Self>) {
        let client = self.api.client.clone();
        let cat_id = category.id;
        let req = UpdateCategoryRequest {
            kind: category.kind,
            name: category.name.clone(),
            is_active: category.is_active,
        };
        let fut = self
            .api
            .run(async move { client.update_category(cat_id, &req).await });
        let fallback_cat = category;

        cx.spawn(async move |this, cx| {
            let res = fut.await;
            let _ = this.update(cx, |this, cx| {
                match res {
                    Ok(remote_cat) => {
                        let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                        this.state.update_money_category_local(
                            remote_cat,
                            None,
                            db_lock.as_deref(),
                            false,
                        );
                    }
                    Err(err) if err.is_network_error() => {
                        let db_lock = this.db.as_ref().and_then(|d| d.lock().ok());
                        this.state.update_money_category_local(
                            fallback_cat,
                            None,
                            db_lock.as_deref(),
                            true,
                        );
                    }
                    Err(err) => {
                        this.state
                            .set_toast(err.user_message(this.state.locale), true);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use umuryango_core_domain::scope::LedgerScope;

    #[test]
    fn build_category_rejects_empty_and_duplicate_names_and_supports_editing() {
        let user_id = Uuid::new_v4();
        let mut state = AppState {
            locale: Locale::En,
            user_id,
            active_scope: LedgerScope::Personal { user_id },
            category_form_kind: CategoryKind::Expense,
            ..Default::default()
        };

        assert!(MoneyCategoryForm::build_category(&state, "   ").is_err());

        let cat = MoneyCategoryForm::build_category(&state, "  School Fees  ")
            .expect("valid expense category");
        assert_eq!(cat.name, "School Fees");
        assert_eq!(cat.kind, CategoryKind::Expense);
        assert_eq!(cat.created_by, Some(user_id));
        assert!(cat.is_active);
        let cat_id = cat.id;

        state.categories.push(cat);

        // Same kind + case-insensitive duplicate rejected when creating
        assert!(MoneyCategoryForm::build_category(&state, "school fees").is_err());

        // Editing the same category allows keeping or changing its name
        state.editing_category_id = Some(cat_id);
        let updated = MoneyCategoryForm::build_category(&state, "Tuition & Fees")
            .expect("valid category update");
        assert_eq!(updated.id, cat_id);
        assert_eq!(updated.name, "Tuition & Fees");
    }
}
