//! Dedicated creation form for Projects, Events & Birthdays, and Household To-Do Tasks.

use chrono::{Datelike, Duration, Months, NaiveDate, Utc};
use gpui_kit::{
    Context, ElementId, FontWeight, IntoElement, ParentElement, SharedString, Styled, div, px,
};
use umuryango_core_domain::models::{ProjectItemKind, TimeMeridiem};
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::RootView;
use crate::common::{
    Button, ButtonSize, ButtonVariant, Calendar, CalendarSelection, Field, Input, Label,
    NativeSelect, NativeSelectOption, Popover, PopoverAlign, PopoverContent, PopoverSide, Select,
    SelectItem, Switch,
};
use crate::components::entity_modal_inputs::EntityModalInputs;
use crate::components::entity_modals::EntityModalDialog;
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::screens::dashboard::formatters::{month_full_name, month_short_name};
use crate::state::AppState;
use crate::theme::{SemanticTheme, ThemeMode};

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
            .child(EntityModalDialog::render_floating_input(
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
                    .child(EntityModalDialog::render_money_input(
                        "modal-project-target",
                        t(locale, "projects.target_amount"),
                        &inputs.amount,
                        theme,
                    ))
                    .child(Self::render_wallet_picker(state, locale, theme, cx))
            }))
            .child(Self::render_date_section(state, locale, theme, cx))
            .children(
                (kind == ProjectItemKind::Task)
                    .then(|| Self::render_task_time_section(state, inputs, locale, theme, cx)),
            )
            .children(is_family.then(|| Self::render_organizer_picker(state, locale, theme, cx)))
            .child(EntityModalDialog::render_textarea_input(
                t(locale, "projects.project_description"),
                &inputs.description,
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

        let border_color = control_border_color(theme);

        let view = cx.entity().clone();
        let select = Select::new("modal-project-kind-select")
            .w_full()
            .outlined(true)
            .radius(theme.radius_lg())
            .height_px(40.0)
            .trigger_bg(theme.bg_canvas)
            .border_color(border_color)
            .focus_border_color(theme.primary_hover)
            .max_content_height(200.0)
            .theme(theme)
            .value(selected.as_str())
            .items(kinds.into_iter().map(|(slug, kind, label)| {
                SelectItem::new(
                    ElementId::Name(format!("modal-project-kind-{slug}").into()),
                    kind.as_str(),
                    label,
                )
            }))
            .on_value_change(move |val: &SharedString, window, cx| {
                let kind = ProjectItemKind::from_str_lossy(val.as_ref());
                view.update(cx, |this, cx| {
                    this.set_project_modal_kind(kind, window, cx);
                });
            });

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "projects.kind_label")).theme(theme))
            .child(select)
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
        let parsed_date = NaiveDate::parse_from_str(current_date, "%Y-%m-%d").ok();
        let is_open = state.entity_form.project_date_picker_open;

        let display_label = match parsed_date {
            Some(d) => format!(
                "{} {}, {}",
                month_short_name(locale, d.month()),
                d.day(),
                d.year()
            ),
            None => t(locale, "projects.pick_date_placeholder"),
        };

        let month_names: [SharedString; 12] =
            std::array::from_fn(|i| SharedString::from(month_full_name(locale, (i + 1) as u32)));
        let weekday_labels: [SharedString; 7] = [
            t(locale, "projects.wk_sun").into(),
            t(locale, "projects.wk_mon").into(),
            t(locale, "projects.wk_tue").into(),
            t(locale, "projects.wk_wed").into(),
            t(locale, "projects.wk_thu").into(),
            t(locale, "projects.wk_fri").into(),
            t(locale, "projects.wk_sat").into(),
        ];

        let view_cal = cx.entity().clone();
        let calendar = Calendar::new("modal-project-calendar")
            .selected_date(parsed_date)
            .month_names(month_names)
            .weekday_labels(weekday_labels)
            .transparent_surface(true)
            .theme(theme)
            .on_select(move |sel, _window, cx| {
                if let CalendarSelection::Single(date) = sel {
                    let iso = date.format("%Y-%m-%d").to_string();
                    view_cal.update(cx, |this, cx| {
                        this.set_project_modal_date(&iso, cx);
                    });
                }
            });

        let view_open = cx.entity().clone();
        let border_color = if is_open {
            theme.primary_hover
        } else {
            theme.border_subtle
        };

        let trigger = div()
            .w_full()
            .h(px(38.0))
            .px(px(12.0))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(app_icon(
                        AppIcon::Calendar,
                        IconSize::Sm,
                        if parsed_date.is_some() {
                            IconTone::AccentPrimary
                        } else {
                            IconTone::Muted
                        },
                        theme,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(if parsed_date.is_some() {
                                theme.text_primary
                            } else {
                                theme.text_muted
                            })
                            .child(display_label),
                    ),
            )
            .child(app_icon(
                AppIcon::ChevronDown,
                IconSize::Sm,
                IconTone::Muted,
                theme,
            ));

        let date_popover = Popover::new("modal-project-date-popover")
            .w_full()
            .open(is_open)
            .on_open_change(move |open, _window, cx| {
                let next = *open;
                view_open.update(cx, |this, cx| {
                    this.state.entity_form.project_date_picker_open = next;
                    cx.notify();
                });
            })
            .trigger(trigger)
            .content(
                PopoverContent::new()
                    .side(PopoverSide::Top)
                    .align(PopoverAlign::Start)
                    .w(px(276.0))
                    .p(px(6.0))
                    .gap(px(4.0))
                    .theme(theme)
                    .child(calendar),
            );

        let date_box = div()
            .w_full()
            .h(px(40.0))
            .rounded(theme.radius_md())
            .bg(theme.bg_canvas)
            .border_1()
            .border_color(border_color)
            .flex()
            .flex_row()
            .items_center()
            .child(div().flex_1().min_w_0().child(date_popover))
            .children(parsed_date.map(|_| {
                div().pr(px(6.0)).flex().items_center().child(
                    Button::new("modal-project-date-clear")
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::IconXs)
                        .icon(AppIcon::Close)
                        .theme(theme)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_project_modal_date("", cx);
                        })),
                )
            }));

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "projects.target_date_label")).theme(theme))
            .child(date_box)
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
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_project_modal_date(&iso, cx);
                            }))
                    })),
            )
    }

    fn render_task_time_section(
        state: &AppState,
        inputs: &EntityModalInputs,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let use_12h = state.entity_form.task_time_use_12h;
        let period = state.entity_form.task_time_period;
        let border_color = control_border_color(theme);

        let view_fmt = cx.entity().clone();
        let format_select = Select::new("modal-project-time-format-select")
            .w(px(116.0))
            .outlined(true)
            .radius(theme.radius_md())
            .height_px(30.0)
            .trigger_bg(theme.bg_canvas)
            .border_color(border_color)
            .focus_border_color(theme.primary_hover)
            .max_content_height(140.0)
            .theme(theme)
            .value(if use_12h { "12h" } else { "24h" })
            .items([
                SelectItem::new(
                    ElementId::Name("modal-project-time-fmt-24h".into()),
                    "24h",
                    t(locale, "projects.time_format_24h"),
                ),
                SelectItem::new(
                    ElementId::Name("modal-project-time-fmt-12h".into()),
                    "12h",
                    t(locale, "projects.time_format_12h"),
                ),
            ])
            .on_value_change(move |val: &SharedString, window, cx| {
                let next_12h = val.as_ref() == "12h";
                view_fmt.update(cx, |this, cx| {
                    this.set_project_time_format(next_12h, window, cx);
                });
            });

        let time_box = |label_text: String, child_input: Input| {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text_muted)
                        .child(label_text),
                )
                .child(
                    div()
                        .w_full()
                        .px(px(12.0))
                        .rounded(theme.radius_md())
                        .bg(theme.bg_canvas)
                        .border_1()
                        .border_color(border_color)
                        .child(child_input),
                )
        };

        let view_period = cx.entity().clone();
        let period_picker = use_12h.then(|| {
            let period_select = Select::new("modal-project-time-period-select")
                .w_full()
                .outlined(true)
                .radius(theme.radius_md())
                .height_px(40.0)
                .trigger_bg(theme.bg_canvas)
                .border_color(border_color)
                .focus_border_color(theme.primary_hover)
                .max_content_height(140.0)
                .theme(theme)
                .value(period.as_str())
                .items([
                    SelectItem::new(
                        ElementId::Name("modal-project-time-am".into()),
                        TimeMeridiem::Am.as_str(),
                        t(locale, "projects.time_am"),
                    ),
                    SelectItem::new(
                        ElementId::Name("modal-project-time-pm".into()),
                        TimeMeridiem::Pm.as_str(),
                        t(locale, "projects.time_pm"),
                    ),
                ])
                .on_value_change(move |val: &SharedString, _window, cx| {
                    let next_period = TimeMeridiem::from_str_lossy(val.as_ref());
                    view_period.update(cx, |this, cx| {
                        this.set_project_time_period(next_period, cx);
                    });
                });

            div()
                .w(px(96.0))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.text_muted)
                        .child(t(locale, "projects.time_period_label")),
                )
                .child(period_select)
        });

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(Label::new(t(locale, "projects.task_time_label")).theme(theme))
                    .child(format_select),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_end()
                    .gap(px(8.0))
                    .child(time_box(
                        t(locale, "projects.hour_label"),
                        Input::new(&inputs.task_hour)
                            .id("modal-project-task-hour")
                            .borderless(true)
                            .theme(theme),
                    ))
                    .child(
                        div()
                            .h(px(40.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_muted)
                            .child(":"),
                    )
                    .child(time_box(
                        t(locale, "projects.minute_label"),
                        Input::new(&inputs.task_minute)
                            .id("modal-project-task-minute")
                            .borderless(true)
                            .theme(theme),
                    ))
                    .children(period_picker),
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

fn control_border_color(theme: &SemanticTheme) -> gpui_kit::Hsla {
    if theme.mode == ThemeMode::Dark {
        theme.text_primary.opacity(0.16)
    } else {
        theme.border_subtle
    }
}
