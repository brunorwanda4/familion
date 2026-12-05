//! Dedicated creation form for Projects, Events & Birthdays, and Household To-Do Tasks.

use chrono::{Datelike, Duration, Months, Utc};
use gpui_kit::{Context, FontWeight, IntoElement, ParentElement, Styled, div, px};
use umuryango_core_domain::models::ProjectItemKind;
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::RootView;
use crate::common::{
    Button, ButtonGroup, ButtonSize, ButtonVariant, Field, Label, NativeSelect, NativeSelectOption,
    Switch, text_field,
};
use crate::components::entity_modal_inputs::EntityModalInputs;
use crate::state::AppState;
use crate::theme::SemanticTheme;

pub struct ProjectForm;

impl ProjectForm {
    pub fn render_fields(
        state: &AppState,
        inputs: &EntityModalInputs,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let kind = state.entity_form.project_kind;
        let needs_money = kind == ProjectItemKind::Savings
            || (kind == ProjectItemKind::Event && state.entity_form.project_connect_savings);
        let is_family = state.active_scope.is_family();

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(Self::render_kind_picker(kind, locale, theme, cx))
            .child(text_field(
                "modal-project-name",
                t(locale, "projects.project_name"),
                &inputs.primary,
                theme,
            ))
            .children((kind == ProjectItemKind::Event).then(|| {
                Self::render_connect_savings_toggle(
                    state.entity_form.project_connect_savings,
                    locale,
                    theme,
                    cx,
                )
            }))
            .children(needs_money.then(|| {
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(text_field(
                        "modal-project-target",
                        format!("{} (RWF)", t(locale, "projects.target_amount")),
                        &inputs.amount,
                        theme,
                    ))
                    .child(Self::render_wallet_picker(state, locale, theme, cx))
            }))
            .child(Self::render_date_section(state, inputs, locale, theme, cx))
            .children(is_family.then(|| Self::render_organizer_picker(state, locale, theme, cx)))
            .child(text_field(
                "modal-project-desc",
                format!(
                    "{} ({})",
                    t(locale, "projects.project_description"),
                    t(locale, "common.optional")
                ),
                &inputs.secondary,
                theme,
            ))
    }

    fn render_kind_picker(
        selected: ProjectItemKind,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let kinds = [
            (
                "savings",
                ProjectItemKind::Savings,
                t(locale, "projects.kind_savings"),
            ),
            (
                "event",
                ProjectItemKind::Event,
                t(locale, "projects.kind_event"),
            ),
            (
                "task",
                ProjectItemKind::Task,
                t(locale, "projects.kind_task"),
            ),
        ];

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "projects.kind_label")).theme(theme))
            .child(
                ButtonGroup::horizontal()
                    .w_full()
                    .children(kinds.into_iter().map(|(slug, kind, label)| {
                        let is_sel = selected == kind;
                        Button::new(format!("modal-project-kind-{slug}"))
                            .variant(if is_sel {
                                ButtonVariant::Default
                            } else {
                                ButtonVariant::Outline
                            })
                            .size(ButtonSize::Xs)
                            .label(label)
                            .flex_1()
                            .theme(theme)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_project_modal_kind(kind, window, cx);
                            }))
                    })),
            )
    }

    fn render_connect_savings_toggle(
        checked: bool,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let view = cx.entity().clone();
        div()
            .w_full()
            .px(px(12.0))
            .py(px(10.0))
            .rounded(theme.radius_md())
            .bg(theme.bg_canvas)
            .border_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_primary)
                            .child(t(locale, "projects.connect_savings_label")),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.text_muted)
                            .child(t(locale, "projects.connect_savings_hint")),
                    ),
            )
            .child(
                Switch::new("modal-project-connect-savings")
                    .checked(checked)
                    .theme(theme)
                    .on_change(move |val, _window, cx| {
                        let next = *val;
                        view.update(cx, |this, cx| {
                            this.state.entity_form.project_connect_savings = next;
                            cx.notify();
                        });
                    }),
            )
    }

    fn render_wallet_picker(
        state: &AppState,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let mut options = vec![NativeSelectOption::new(
            "",
            t(locale, "projects.no_wallet_linked"),
        )];
        for w in state.active_wallets() {
            options.push(NativeSelectOption::new(w.id.to_string(), w.name.clone()));
        }

        let selected_val = state
            .entity_form
            .project_wallet_id
            .filter(|id| state.active_wallets().iter().any(|w| w.id == *id))
            .map(|id| id.to_string())
            .unwrap_or_default();

        let view = cx.entity().clone();
        let select = NativeSelect::new("modal-project-wallet-select")
            .boxed(true)
            .value(selected_val)
            .options(options)
            .theme(theme)
            .on_change(move |val, _window, cx| {
                let parsed = Uuid::parse_str(val.as_ref()).ok();
                view.update(cx, |this, cx| {
                    this.state.entity_form.project_wallet_id = parsed;
                    cx.notify();
                });
            });

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "projects.linked_wallet_label")).theme(theme))
            .child(select)
    }

    fn render_date_section(
        state: &AppState,
        inputs: &EntityModalInputs,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let today = Utc::now().date_naive();
        let days_to_fri = (4i64 - i64::from(today.weekday().num_days_from_monday())).rem_euclid(7);
        let this_friday = today + Duration::days(days_to_fri);
        let next_month = today.checked_add_months(Months::new(1)).unwrap_or(today);
        let six_months = today.checked_add_months(Months::new(6)).unwrap_or(today);

        let presets = [
            (
                "today",
                today.format("%Y-%m-%d").to_string(),
                t(locale, "projects.preset_today"),
            ),
            (
                "friday",
                this_friday.format("%Y-%m-%d").to_string(),
                t(locale, "projects.preset_friday"),
            ),
            (
                "next-month",
                next_month.format("%Y-%m-%d").to_string(),
                t(locale, "projects.preset_next_month"),
            ),
            (
                "6-months",
                six_months.format("%Y-%m-%d").to_string(),
                t(locale, "projects.preset_6_months"),
            ),
        ];
        let current_date = state.entity_form.date_text.trim();

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(text_field(
                "modal-project-date",
                t(locale, "projects.target_date_label"),
                &inputs.target_date,
                theme,
            ))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(6.0))
                    .children(presets.into_iter().map(|(slug, iso, label)| {
                        let is_sel = current_date == iso;
                        Button::new(format!("modal-project-date-preset-{slug}"))
                            .variant(if is_sel {
                                ButtonVariant::Default
                            } else {
                                ButtonVariant::Outline
                            })
                            .size(ButtonSize::Xs)
                            .label(label)
                            .theme(theme)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_project_modal_date(&iso, window, cx);
                            }))
                    })),
            )
    }

    fn render_organizer_picker(
        state: &AppState,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let mut options = vec![NativeSelectOption::new(
            "",
            t(locale, "projects.unassigned_member"),
        )];
        for member in state.family_members.iter().filter(|m| m.is_active) {
            let name = member
                .display_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&member.full_name)
                .to_string();
            options.push(NativeSelectOption::new(member.user_id.to_string(), name));
        }

        let selected_val = state
            .entity_form
            .project_assigned_to
            .filter(|id| state.family_members.iter().any(|m| m.user_id == *id))
            .map(|id| id.to_string())
            .unwrap_or_default();

        let view = cx.entity().clone();
        let select = NativeSelect::new("modal-project-assignee-select")
            .boxed(true)
            .value(selected_val)
            .options(options)
            .theme(theme)
            .on_change(move |val, _window, cx| {
                let parsed = Uuid::parse_str(val.as_ref()).ok();
                view.update(cx, |this, cx| {
                    this.state.entity_form.project_assigned_to = parsed;
                    cx.notify();
                });
            });

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "projects.organizer_label")).theme(theme))
            .child(select)
    }
}
