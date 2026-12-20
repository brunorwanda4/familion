//! Creation & Edit form for Recurring Rules (`ActiveModal::AddRecurring` / `EditRecurring`),
//! using `RadioGroup`, `Select`, `Calendar` (inside `Popover`), and `RecurringRecipientPicker`.

use chrono::{Datelike, Duration, Months, NaiveDate, Utc};
use gpui_kit::{
    Context, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString, Styled, div,
    px,
};
use umuryango_core_domain::models::{CategoryKind, RecurringFrequency, TransactionType};
use umuryango_i18n::{Locale, t, t_args};
use uuid::Uuid;

use crate::RootView;
use crate::common::{
    Calendar, CalendarSelection, Field, Label, Popover, PopoverAlign, PopoverContent, PopoverSide,
    RadioGroupContainer, RadioGroupItem, Select, SelectItem,
};
use crate::components::entity_modal_inputs::EntityModalInputs;
use crate::components::entity_modals::EntityModalDialog;
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::components::quick_entry::QuickEntryDialog;
use crate::components::recurring_recipient_picker::RecurringRecipientPicker;
use crate::screens::dashboard::formatters::{month_full_name, month_short_name};
use crate::state::{ActiveModal, AppState};
use crate::theme::{SemanticTheme, ThemeMode};

pub struct RecurringForm;

impl RecurringForm {
    pub fn render_fields(
        is_edit: bool,
        state: &AppState,
        inputs: &EntityModalInputs,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let freq = state.entity_form.recurring_frequency;
        let today = Utc::now().date_naive();
        let computed_due = compute_recurring_next_due_date(
            today,
            freq,
            state.entity_form.recurring_weekday,
            state.entity_form.recurring_month_day,
            state.entity_form.recurring_yearly_month,
            state.entity_form.recurring_yearly_day,
        );
        let next_due = if is_edit {
            state
                .entity_form
                .recurring_next_due_override
                .unwrap_or(computed_due)
        } else {
            computed_due
        };
        let preview_date = format!(
            "{} {}, {}",
            month_short_name(locale, next_due.month()),
            next_due.day(),
            next_due.year()
        );

        let mut form = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(Self::render_type_radio(
                state.entity_form.recurring_tx_type,
                locale,
                theme,
                cx,
            ))
            .child(EntityModalDialog::render_floating_input(
                "modal-recurring-title",
                t(locale, "money_page.recurring_title_label"),
                &inputs.primary,
                theme,
            ))
            .child(EntityModalDialog::render_money_input(
                "modal-recurring-amount",
                t(locale, "common.amount"),
                &inputs.amount,
                theme,
            ))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_start()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(Self::render_frequency_select(freq, locale, theme, cx)),
                            )
                            .child(div().flex_1().min_w_0().child(
                                Self::render_schedule_day_picker(
                                    state, today, next_due, locale, theme, cx,
                                ),
                            )),
                    )
                    .children((!is_edit).then(|| {
                        div().text_xs().text_color(theme.text_muted).child(t_args(
                            locale,
                            "money_page.recurring_next_due_preview",
                            &[("date", &preview_date)],
                        ))
                    })),
            );

        if is_edit {
            form = form.child(Self::render_next_due_override_picker(
                next_due,
                state.entity_form.recurring_date_picker_open,
                locale,
                theme,
                cx,
            ));
        }

        form = form
            .child(Self::render_wallet_select(state, locale, theme, cx))
            .child(Self::render_category_select(state, locale, theme, cx));

        if state.entity_form.recurring_tx_type == TransactionType::Expense {
            form = form.child(RecurringRecipientPicker::render(
                state, inputs, locale, theme, cx,
            ));
        }

        form
    }

    fn render_type_radio(
        selected: TransactionType,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let selected_idx = if selected == TransactionType::Expense {
            Some(1usize)
        } else {
            Some(0usize)
        };
        let view = cx.entity().clone();

        Field::new()
            .gap(px(8.0))
            .theme(theme)
            .child(Label::new(t(locale, "money_page.col_type")).theme(theme))
            .child(
                RadioGroupContainer::horizontal("modal-recurring-type-radio")
                    .gap(px(24.0))
                    .selected_index(selected_idx)
                    .disabled(false)
                    .item(
                        RadioGroupItem::new("modal-rec-type-income")
                            .label(t(locale, "money_page.legend_income"))
                            .primary_accent(true),
                    )
                    .item(
                        RadioGroupItem::new("modal-rec-type-expense")
                            .label(t(locale, "money_page.legend_expenses"))
                            .primary_accent(true),
                    )
                    .theme(theme)
                    .on_change(move |idx, _window, cx| {
                        let kind = if *idx == 1 {
                            TransactionType::Expense
                        } else {
                            TransactionType::Income
                        };
                        view.update(cx, |this, cx| {
                            this.state.entity_form.recurring_tx_type = kind;
                            let cats = QuickEntryDialog::categories_for_kind(
                                &this.state,
                                category_kind_for_tx(kind),
                            );
                            this.state.entity_form.recurring_category = resolve_selected_category(
                                &this.state.entity_form.recurring_category,
                                &cats,
                            );
                            cx.notify();
                        });
                    }),
            )
    }

    fn render_frequency_select(
        selected: RecurringFrequency,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let view = cx.entity().clone();
        let select = styled_outlined_select("modal-recurring-frequency-select", theme)
            .value(selected.as_str())
            .max_content_height(220.0)
            .items(RecurringFrequency::ALL.into_iter().map(|freq| {
                let slug = freq.as_str();
                SelectItem::new(
                    ElementId::Name(format!("modal-rec-freq-{slug}").into()),
                    slug,
                    frequency_label(locale, freq),
                )
            }))
            .on_value_change(move |val: &SharedString, _window, cx| {
                let freq = RecurringFrequency::from_str_lossy(val.as_ref());
                view.update(cx, |this, cx| {
                    this.state.entity_form.recurring_frequency = freq;
                    this.state.entity_form.recurring_date_picker_open = false;
                    if matches!(
                        this.state.active_modal,
                        Some(ActiveModal::EditRecurring { .. })
                    ) {
                        let f = &this.state.entity_form;
                        let recomputed = compute_recurring_next_due_date(
                            Utc::now().date_naive(),
                            f.recurring_frequency,
                            f.recurring_weekday,
                            f.recurring_month_day,
                            f.recurring_yearly_month,
                            f.recurring_yearly_day,
                        );
                        this.state.entity_form.recurring_next_due_override = Some(recomputed);
                    }
                    cx.notify();
                });
            });

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "money_page.frequency_label")).theme(theme))
            .child(select)
    }

    fn render_schedule_day_picker(
        state: &AppState,
        today: NaiveDate,
        next_due: NaiveDate,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        match state.entity_form.recurring_frequency {
            RecurringFrequency::Weekly => {
                Self::render_weekday_select(state.entity_form.recurring_weekday, locale, theme, cx)
                    .into_any_element()
            }
            RecurringFrequency::Monthly | RecurringFrequency::Quarterly => {
                Self::render_month_day_select(
                    state.entity_form.recurring_frequency,
                    state.entity_form.recurring_month_day,
                    locale,
                    theme,
                    cx,
                )
                .into_any_element()
            }
            RecurringFrequency::Yearly => Self::render_yearly_calendar_picker(
                state.entity_form.recurring_yearly_month,
                state.entity_form.recurring_yearly_day,
                state.entity_form.recurring_date_picker_open,
                today,
                next_due,
                locale,
                theme,
                cx,
            )
            .into_any_element(),
        }
    }

    fn render_weekday_select(
        selected_weekday: u32,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let view = cx.entity().clone();
        let active_day = selected_weekday.min(6);
        let select = styled_outlined_select("modal-recurring-weekday-select", theme)
            .value(active_day.to_string())
            .placeholder(t(locale, "money_page.recurring_select_day_placeholder"))
            .max_content_height(240.0)
            .items((0u32..=6u32).map(|day_idx| {
                SelectItem::new(
                    ElementId::Name(format!("modal-rec-weekday-{day_idx}").into()),
                    day_idx.to_string(),
                    weekday_full_name(locale, day_idx),
                )
            }))
            .on_value_change(move |val: &SharedString, _window, cx| {
                if let Ok(day_idx) = val.parse::<u32>() {
                    view.update(cx, |this, cx| {
                        this.state.entity_form.recurring_weekday = day_idx.min(6);
                        if matches!(
                            this.state.active_modal,
                            Some(ActiveModal::EditRecurring { .. })
                        ) {
                            let f = &this.state.entity_form;
                            let recomputed = compute_recurring_next_due_date(
                                Utc::now().date_naive(),
                                f.recurring_frequency,
                                f.recurring_weekday,
                                f.recurring_month_day,
                                f.recurring_yearly_month,
                                f.recurring_yearly_day,
                            );
                            this.state.entity_form.recurring_next_due_override = Some(recomputed);
                        }
                        cx.notify();
                    });
                }
            });

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "money_page.recurring_weekday_label")).theme(theme))
            .child(select)
    }

    fn render_month_day_select(
        freq: RecurringFrequency,
        selected_day: u32,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let view = cx.entity().clone();
        let active_day = selected_day.clamp(1, 31);
        let label_key = if freq == RecurringFrequency::Quarterly {
            "money_page.recurring_quarter_day_label"
        } else {
            "money_page.recurring_month_day_label"
        };
        let select = styled_outlined_select("modal-recurring-monthday-select", theme)
            .value(active_day.to_string())
            .placeholder(t(locale, "money_page.recurring_select_day_placeholder"))
            .max_content_height(220.0)
            .items((1u32..=31u32).map(|day| {
                let day_str = day.to_string();
                SelectItem::new(
                    ElementId::Name(format!("modal-rec-monthday-{day}").into()),
                    day_str.clone(),
                    t_args(
                        locale,
                        "money_page.recurring_day_number",
                        &[("day", &day_str)],
                    ),
                )
            }))
            .on_value_change(move |val: &SharedString, _window, cx| {
                if let Ok(day) = val.parse::<u32>() {
                    view.update(cx, |this, cx| {
                        this.state.entity_form.recurring_month_day = day.clamp(1, 31);
                        if matches!(
                            this.state.active_modal,
                            Some(ActiveModal::EditRecurring { .. })
                        ) {
                            let f = &this.state.entity_form;
                            let recomputed = compute_recurring_next_due_date(
                                Utc::now().date_naive(),
                                f.recurring_frequency,
                                f.recurring_weekday,
                                f.recurring_month_day,
                                f.recurring_yearly_month,
                                f.recurring_yearly_day,
                            );
                            this.state.entity_form.recurring_next_due_override = Some(recomputed);
                        }
                        cx.notify();
                    });
                }
            });

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, label_key)).theme(theme))
            .child(select)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_yearly_calendar_picker(
        yearly_month: u32,
        yearly_day: u32,
        is_open: bool,
        today: NaiveDate,
        next_due: NaiveDate,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let month_num = yearly_month.clamp(1, 12);
        let day_num = yearly_day.clamp(1, 31);
        let month_label = month_full_name(locale, month_num);
        let day_str = day_num.to_string();
        let display_label = t_args(
            locale,
            "money_page.recurring_yearly_month_day",
            &[("month", &month_label), ("day", &day_str)],
        );

        let calendar_date = if next_due >= today { next_due } else { today };
        let view_cal = cx.entity().clone();
        let calendar = Calendar::new("modal-recurring-yearly-calendar")
            .selected_date(Some(calendar_date))
            .month_names(localized_month_names(locale))
            .weekday_labels(localized_weekday_labels(locale))
            .transparent_surface(true)
            .theme(theme)
            .on_select(move |sel, _window, cx| {
                if let CalendarSelection::Single(date) = sel {
                    view_cal.update(cx, |this, cx| {
                        this.state.entity_form.recurring_yearly_month = date.month();
                        this.state.entity_form.recurring_yearly_day = date.day();
                        this.state.entity_form.recurring_date_picker_open = false;
                        if matches!(
                            this.state.active_modal,
                            Some(ActiveModal::EditRecurring { .. })
                        ) {
                            this.state.entity_form.recurring_next_due_override = Some(*date);
                        }
                        cx.notify();
                    });
                }
            });

        let trigger = date_trigger(
            "modal-recurring-yearly-trigger",
            display_label,
            is_open,
            theme,
        );
        let view_open = cx.entity().clone();
        let popover = Popover::new("modal-recurring-yearly-popover")
            .w_full()
            .open(is_open)
            .on_open_change(move |open, _window, cx| {
                let next = *open;
                view_open.update(cx, |this, cx| {
                    this.state.entity_form.recurring_date_picker_open = next;
                    cx.notify();
                });
            })
            .trigger(trigger)
            .content(
                PopoverContent::new()
                    .side(PopoverSide::Top)
                    .align(PopoverAlign::End)
                    .w(px(276.0))
                    .p(px(6.0))
                    .gap(px(4.0))
                    .theme(theme)
                    .child(calendar),
            );

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "money_page.recurring_yearly_date_label")).theme(theme))
            .child(popover)
    }

    fn render_next_due_override_picker(
        next_due: NaiveDate,
        is_open: bool,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let display_label = format!(
            "{} {}, {} ({})",
            month_full_name(locale, next_due.month()),
            next_due.day(),
            next_due.year(),
            next_due.format("%Y-%m-%d")
        );

        let view_cal = cx.entity().clone();
        let calendar = Calendar::new("modal-recurring-next-due-calendar")
            .selected_date(Some(next_due))
            .month_names(localized_month_names(locale))
            .weekday_labels(localized_weekday_labels(locale))
            .transparent_surface(true)
            .theme(theme)
            .on_select(move |sel, _window, cx| {
                if let CalendarSelection::Single(date) = sel {
                    view_cal.update(cx, |this, cx| {
                        this.state.entity_form.recurring_next_due_override = Some(*date);
                        this.state.entity_form.recurring_weekday =
                            date.weekday().num_days_from_monday();
                        this.state.entity_form.recurring_month_day = date.day();
                        this.state.entity_form.recurring_yearly_month = date.month();
                        this.state.entity_form.recurring_yearly_day = date.day();
                        this.state.entity_form.recurring_date_picker_open = false;
                        cx.notify();
                    });
                }
            });

        let trigger = date_trigger(
            "modal-recurring-next-due-trigger",
            display_label,
            is_open,
            theme,
        );
        let view_open = cx.entity().clone();
        let popover = Popover::new("modal-recurring-next-due-popover")
            .w_full()
            .open(is_open)
            .on_open_change(move |open, _window, cx| {
                let next = *open;
                view_open.update(cx, |this, cx| {
                    this.state.entity_form.recurring_date_picker_open = next;
                    cx.notify();
                });
            })
            .trigger(trigger)
            .content(
                PopoverContent::new()
                    .side(PopoverSide::Bottom)
                    .align(PopoverAlign::Start)
                    .w(px(276.0))
                    .p(px(6.0))
                    .gap(px(4.0))
                    .theme(theme)
                    .child(calendar),
            );

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "money_page.recurring_next_due_label")).theme(theme))
            .child(popover)
    }

    fn render_wallet_select(
        state: &AppState,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let wallets = state.active_wallets();
        let active_id = state
            .entity_form
            .recurring_wallet_id
            .filter(|id| wallets.iter().any(|w| w.id == *id))
            .or_else(|| wallets.first().map(|w| w.id));

        let wallet_label = if state.entity_form.recurring_tx_type == TransactionType::Expense {
            t(locale, "money_page.recurring_source_wallet_label")
        } else {
            t(locale, "money_page.recurring_income_wallet_label")
        };

        let view = cx.entity().clone();
        let mut select = styled_outlined_select("modal-recurring-wallet-select", theme)
            .max_content_height(200.0)
            .disabled(wallets.is_empty())
            .placeholder(if wallets.is_empty() {
                t(locale, "money_page.recurring_no_wallets_available")
            } else {
                t(locale, "money_page.recurring_select_wallet_placeholder")
            })
            .items(wallets.iter().map(|w| {
                SelectItem::new(
                    ElementId::Name(format!("modal-rec-wallet-{}", w.id).into()),
                    w.id.to_string(),
                    w.name.clone(),
                )
            }))
            .on_value_change(move |val: &SharedString, _window, cx| {
                if let Ok(wid) = Uuid::parse_str(val.as_ref()) {
                    view.update(cx, |this, cx| {
                        this.state.entity_form.recurring_wallet_id = Some(wid);
                        cx.notify();
                    });
                }
            });

        if let Some(wid) = active_id {
            select = select.value(wid.to_string());
        }

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(wallet_label).theme(theme))
            .child(select)
    }

    fn render_category_select(
        state: &AppState,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let cat_kind = category_kind_for_tx(state.entity_form.recurring_tx_type);
        let categories = QuickEntryDialog::categories_for_kind(state, cat_kind);
        let selected_category =
            resolve_selected_category(&state.entity_form.recurring_category, &categories);

        let view = cx.entity().clone();
        let mut select = styled_outlined_select("modal-recurring-category-select", theme)
            .max_content_height(200.0)
            .disabled(categories.is_empty())
            .placeholder(t(
                locale,
                "money_page.recurring_select_category_placeholder",
            ))
            .items(categories.iter().enumerate().map(|(idx, cat)| {
                SelectItem::new(
                    ElementId::Name(format!("modal-rec-category-{idx}").into()),
                    cat.clone(),
                    cat.clone(),
                )
            }))
            .on_value_change(move |val: &SharedString, _window, cx| {
                view.update(cx, |this, cx| {
                    this.state.entity_form.recurring_category = val.to_string();
                    cx.notify();
                });
            });

        if !selected_category.is_empty() {
            select = select.value(selected_category);
        }

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "transactions.category")).theme(theme))
            .child(select)
    }
}

fn localized_month_names(locale: Locale) -> [SharedString; 12] {
    std::array::from_fn(|i| SharedString::from(month_full_name(locale, (i + 1) as u32)))
}

fn localized_weekday_labels(locale: Locale) -> [SharedString; 7] {
    [
        t(locale, "projects.wk_sun").into(),
        t(locale, "projects.wk_mon").into(),
        t(locale, "projects.wk_tue").into(),
        t(locale, "projects.wk_wed").into(),
        t(locale, "projects.wk_thu").into(),
        t(locale, "projects.wk_fri").into(),
        t(locale, "projects.wk_sat").into(),
    ]
}

fn date_trigger(
    id: &'static str,
    display_label: String,
    is_open: bool,
    theme: &SemanticTheme,
) -> impl IntoElement {
    let border_color = if is_open {
        theme.primary_hover
    } else {
        control_border_color(theme)
    };

    div()
        .id(id)
        .w_full()
        .h(px(40.0))
        .px(px(12.0))
        .rounded(theme.radius_lg())
        .bg(theme.bg_canvas)
        .border_1()
        .border_color(border_color)
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(6.0))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(app_icon(
                    AppIcon::Calendar,
                    IconSize::Sm,
                    IconTone::AccentPrimary,
                    theme,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .text_color(theme.text_primary)
                        .child(display_label),
                ),
        )
        .child(app_icon(
            AppIcon::ChevronDown,
            IconSize::Sm,
            IconTone::Muted,
            theme,
        ))
}

pub(crate) fn category_kind_for_tx(tx_type: TransactionType) -> CategoryKind {
    match tx_type {
        TransactionType::Income => CategoryKind::Income,
        TransactionType::Expense | TransactionType::Handover => CategoryKind::Expense,
    }
}

pub(crate) fn resolve_selected_category(current: &str, available: &[String]) -> String {
    let trimmed = current.trim();
    if !trimmed.is_empty()
        && let Some(matched) = available
            .iter()
            .find(|cat| cat.eq_ignore_ascii_case(trimmed))
    {
        return matched.clone();
    }
    available.first().cloned().unwrap_or_default()
}

pub(crate) fn compute_recurring_next_due_date(
    today: NaiveDate,
    freq: RecurringFrequency,
    weekday: u32,
    month_day: u32,
    yearly_month: u32,
    yearly_day: u32,
) -> NaiveDate {
    match freq {
        RecurringFrequency::Weekly => {
            let target = weekday.min(6) as i64;
            let current = today.weekday().num_days_from_monday() as i64;
            let delta = (target - current).rem_euclid(7);
            today + Duration::days(delta)
        }
        RecurringFrequency::Monthly | RecurringFrequency::Quarterly => {
            let desired_day = month_day.clamp(1, 31);
            let candidate_this_month = clamp_day_in_month(today.year(), today.month(), desired_day);
            if candidate_this_month >= today {
                candidate_this_month
            } else {
                let next_month = today.checked_add_months(Months::new(1)).unwrap_or(today);
                clamp_day_in_month(next_month.year(), next_month.month(), desired_day)
            }
        }
        RecurringFrequency::Yearly => {
            let target_month = yearly_month.clamp(1, 12);
            let target_day = yearly_day.clamp(1, 31);
            for offset in 0..=8 {
                let year = today.year() + offset;
                if let Some(candidate) = NaiveDate::from_ymd_opt(year, target_month, target_day)
                    && candidate >= today
                {
                    return candidate;
                }
            }
            let next_year = today.year() + 1;
            let fallback_this_year = clamp_day_in_month(today.year(), target_month, target_day);
            if fallback_this_year >= today {
                fallback_this_year
            } else {
                clamp_day_in_month(next_year, target_month, target_day)
            }
        }
    }
}

fn clamp_day_in_month(year: i32, month: u32, desired_day: u32) -> NaiveDate {
    let clamped_month = month.clamp(1, 12);
    let max_day = days_in_month(year, clamped_month);
    NaiveDate::from_ymd_opt(year, clamped_month, desired_day.clamp(1, max_day))
        .or_else(|| NaiveDate::from_ymd_opt(year, clamped_month, 1))
        .unwrap_or(NaiveDate::MIN)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if is_leap { 29 } else { 28 }
        }
        _ => 30,
    }
}

fn frequency_label(locale: Locale, freq: RecurringFrequency) -> String {
    let key = match freq {
        RecurringFrequency::Weekly => "money_page.freq_weekly",
        RecurringFrequency::Monthly => "money_page.freq_monthly",
        RecurringFrequency::Quarterly => "money_page.freq_quarterly",
        RecurringFrequency::Yearly => "money_page.freq_yearly",
    };
    t(locale, key)
}

fn weekday_full_name(locale: Locale, weekday_num_from_mon: u32) -> String {
    let key = match weekday_num_from_mon.min(6) {
        0 => "projects.weekday_mon",
        1 => "projects.weekday_tue",
        2 => "projects.weekday_wed",
        3 => "projects.weekday_thu",
        4 => "projects.weekday_fri",
        5 => "projects.weekday_sat",
        _ => "projects.weekday_sun",
    };
    t(locale, key)
}

fn control_border_color(theme: &SemanticTheme) -> gpui_kit::Hsla {
    if theme.mode == ThemeMode::Dark {
        theme.text_primary.opacity(0.16)
    } else {
        theme.border_subtle
    }
}

fn styled_outlined_select(id: &'static str, theme: &SemanticTheme) -> Select {
    Select::new(id)
        .w_full()
        .outlined(true)
        .radius(theme.radius_lg())
        .height_px(40.0)
        .trigger_bg(theme.bg_canvas)
        .border_color(control_border_color(theme))
        .focus_border_color(theme.primary_hover)
        .theme(theme)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("valid test date")
    }

    #[test]
    fn weekly_schedule_picks_same_day_or_wraps_next_week() {
        let mon = d(2026, 4, 6);
        assert_eq!(
            compute_recurring_next_due_date(mon, RecurringFrequency::Weekly, 0, 1, 1, 1),
            d(2026, 4, 6)
        );
        assert_eq!(
            compute_recurring_next_due_date(mon, RecurringFrequency::Weekly, 4, 1, 1, 1),
            d(2026, 4, 10)
        );

        let fri = d(2026, 4, 10);
        assert_eq!(
            compute_recurring_next_due_date(fri, RecurringFrequency::Weekly, 0, 1, 1, 1),
            d(2026, 4, 13)
        );
    }

    #[test]
    fn monthly_and_quarterly_clamp_short_months_and_advance_when_passed() {
        assert_eq!(
            compute_recurring_next_due_date(
                d(2026, 2, 1),
                RecurringFrequency::Monthly,
                0,
                31,
                1,
                1
            ),
            d(2026, 2, 28)
        );
        assert_eq!(
            compute_recurring_next_due_date(
                d(2026, 4, 15),
                RecurringFrequency::Monthly,
                0,
                10,
                1,
                1
            ),
            d(2026, 5, 10)
        );
        assert_eq!(
            compute_recurring_next_due_date(
                d(2026, 1, 31),
                RecurringFrequency::Quarterly,
                0,
                31,
                1,
                1
            ),
            d(2026, 1, 31)
        );
    }

    #[test]
    fn yearly_schedule_rolls_over_and_handles_leap_day() {
        assert_eq!(
            compute_recurring_next_due_date(
                d(2026, 4, 6),
                RecurringFrequency::Yearly,
                0,
                1,
                12,
                25
            ),
            d(2026, 12, 25)
        );
        assert_eq!(
            compute_recurring_next_due_date(d(2026, 4, 6), RecurringFrequency::Yearly, 0, 1, 1, 15),
            d(2027, 1, 15)
        );
        assert_eq!(
            compute_recurring_next_due_date(d(2026, 4, 6), RecurringFrequency::Yearly, 0, 1, 2, 29),
            d(2028, 2, 29)
        );
    }

    #[test]
    fn category_resolution_keeps_matching_and_falls_back_to_first() {
        let cats = vec!["Salary".to_string(), "Gift".to_string()];
        assert_eq!(resolve_selected_category("gift", &cats), "Gift");
        assert_eq!(resolve_selected_category("Food", &cats), "Salary");
        assert_eq!(resolve_selected_category("", &[]), "");
    }
}
