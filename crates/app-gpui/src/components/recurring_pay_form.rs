//! Modal body for recording a Recurring Payment (`ActiveModal::PayRecurring`),
//! supporting actual payment date selection, live Early/On-Time/Late preview,
//! source/destination wallet override, Expense recipient person & wallet, and note.

use chrono::{Datelike, Duration, NaiveDate, Utc};
use gpui_kit::{
    Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    Styled, div, px,
};
use umuryango_core_domain::models::{RecurringPaymentTiming, TransactionType};
use umuryango_i18n::{Locale, t};
use uuid::Uuid;

use crate::RootView;
use crate::actions_recurring::format_timing_text;
use crate::common::{
    Alert, AlertDescription, Button, ButtonSize, ButtonVariant, Calendar, CalendarSelection, Field,
    Label, Popover, PopoverAlign, PopoverContent, PopoverSide, Select, SelectItem,
};
use crate::components::entity_modal_inputs::EntityModalInputs;
use crate::components::entity_modals::EntityModalDialog;
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::components::recurring_recipient_picker::RecurringRecipientPicker;
use crate::screens::dashboard::formatters::month_full_name;
use crate::state::AppState;
use crate::theme::{SemanticTheme, ThemeMode};

pub struct RecurringPayForm;

impl RecurringPayForm {
    pub fn render_fields(
        rule_id: Uuid,
        state: &AppState,
        inputs: &EntityModalInputs,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let Some(rule) = state
            .recurring_rules
            .iter()
            .find(|r| r.id == rule_id)
            .cloned()
        else {
            return Alert::new()
                .icon(AppIcon::Info)
                .theme(theme)
                .child(
                    AlertDescription::new(t(locale, "money_page.recurring_not_found")).theme(theme),
                )
                .into_any_element();
        };

        let today = Utc::now().date_naive();
        let paid_date = state.entity_form.recurring_pay_date;
        let scheduled_due = rule.next_due_date;
        let timing = RecurringPaymentTiming::from_dates(scheduled_due, paid_date);
        let timing_label = format_timing_text(locale, timing);
        let timing_color = match timing {
            RecurringPaymentTiming::Early { .. } => theme.income_color,
            RecurringPaymentTiming::OnTime => theme.primary_hover,
            RecurringPaymentTiming::Late { .. } => theme.expense_color,
        };

        let scheduled_date_label = format!(
            "{} {}, {}",
            month_full_name(locale, scheduled_due.month()),
            scheduled_due.day(),
            scheduled_due.year()
        );

        let summary_strip = div()
            .w_full()
            .p(px(12.0))
            .rounded(theme.radius_lg())
            .bg(theme.bg_canvas)
            .border_1()
            .border_color(theme.border_subtle.opacity(0.85))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.text_primary)
                            .child(rule.title.clone()),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(theme.radius_md())
                            .bg(timing_color.opacity(0.15))
                            .border_1()
                            .border_color(timing_color.opacity(0.45))
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(timing_color)
                            .child(timing_label),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.text_muted)
                            .child(t(locale, "money_page.recurring_scheduled_due_label")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.text_primary)
                            .child(scheduled_date_label),
                    ),
            );

        let wallet_label = if rule.tx_type == TransactionType::Expense {
            t(locale, "money_page.recurring_source_wallet_label")
        } else {
            t(locale, "money_page.recurring_income_wallet_label")
        };

        let mut body = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(summary_strip)
            .child(Self::render_pay_date_picker(
                paid_date,
                scheduled_due,
                today,
                state.entity_form.recurring_pay_date_picker_open,
                locale,
                theme,
                cx,
            ))
            .child(EntityModalDialog::render_money_input(
                "modal-recurring-pay-amount",
                t(locale, "common.amount"),
                &inputs.amount,
                theme,
            ))
            .child(Self::render_wallet_select(
                state,
                wallet_label,
                locale,
                theme,
                cx,
            ));

        if rule.tx_type == TransactionType::Expense {
            body = body.child(RecurringRecipientPicker::render(
                state, inputs, locale, theme, cx,
            ));
        }

        let note_label = format!(
            "{} ({})",
            t(locale, "money_page.recurring_note_label"),
            t(locale, "common.optional")
        );
        body = body.child(EntityModalDialog::render_floating_input(
            "modal-recurring-pay-note",
            note_label,
            &inputs.secondary,
            theme,
        ));

        body.into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_pay_date_picker(
        paid_date: NaiveDate,
        scheduled_due: NaiveDate,
        today: NaiveDate,
        is_open: bool,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let display_label = format!(
            "{} {}, {} ({})",
            month_full_name(locale, paid_date.month()),
            paid_date.day(),
            paid_date.year(),
            paid_date.format("%Y-%m-%d")
        );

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
        let calendar = Calendar::new("modal-recurring-pay-date-calendar")
            .selected_date(Some(paid_date))
            .month_names(month_names)
            .weekday_labels(weekday_labels)
            .transparent_surface(true)
            .theme(theme)
            .on_select(move |sel, _window, cx| {
                if let CalendarSelection::Single(date) = sel {
                    view_cal.update(cx, |this, cx| {
                        this.state.entity_form.recurring_pay_date = *date;
                        this.state.entity_form.recurring_pay_date_picker_open = false;
                        cx.notify();
                    });
                }
            });

        let border_color = if is_open {
            theme.primary_hover
        } else {
            control_border_color(theme)
        };

        let trigger = div()
            .id("modal-recurring-pay-date-trigger")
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
            ));

        let view_open = cx.entity().clone();
        let popover = Popover::new("modal-recurring-pay-date-popover")
            .w_full()
            .open(is_open)
            .on_open_change(move |open, _window, cx| {
                let next = *open;
                view_open.update(cx, |this, cx| {
                    this.state.entity_form.recurring_pay_date_picker_open = next;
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

        let yesterday = today - Duration::days(1);
        let presets = [
            (
                "due",
                t(locale, "money_page.recurring_due_preset_due"),
                scheduled_due,
            ),
            ("today", t(locale, "dashboard.today_label"), today),
            (
                "yesterday",
                t(locale, "dashboard.yesterday_label"),
                yesterday,
            ),
        ];

        Field::new()
            .gap(px(6.0))
            .theme(theme)
            .child(Label::new(t(locale, "money_page.recurring_actual_pay_date_label")).theme(theme))
            .child(popover)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(6.0))
                    .children(presets.into_iter().map(|(slug, label, target_date)| {
                        let selected = paid_date == target_date;
                        let variant = if selected {
                            ButtonVariant::Default
                        } else {
                            ButtonVariant::Outline
                        };
                        Button::new(ElementId::Name(
                            format!("modal-rec-pay-preset-{slug}").into(),
                        ))
                        .variant(variant)
                        .size(ButtonSize::Xs)
                        .label(label)
                        .theme(theme)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.entity_form.recurring_pay_date = target_date;
                            this.state.entity_form.recurring_pay_date_picker_open = false;
                            cx.notify();
                        }))
                    })),
            )
    }

    fn render_wallet_select(
        state: &AppState,
        label: String,
        locale: Locale,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let wallets = state.active_wallets();
        let active_id = state
            .entity_form
            .recurring_pay_wallet_id
            .filter(|id| wallets.iter().any(|w| w.id == *id))
            .or_else(|| wallets.first().map(|w| w.id));

        let view = cx.entity().clone();
        let mut select = Select::new("modal-recurring-pay-wallet-select")
            .w_full()
            .outlined(true)
            .radius(theme.radius_lg())
            .height_px(40.0)
            .trigger_bg(theme.bg_canvas)
            .border_color(control_border_color(theme))
            .focus_border_color(theme.primary_hover)
            .max_content_height(200.0)
            .theme(theme)
            .disabled(wallets.is_empty())
            .placeholder(if wallets.is_empty() {
                t(locale, "money_page.recurring_no_wallets_available")
            } else {
                t(locale, "money_page.recurring_select_wallet_placeholder")
            })
            .items(wallets.iter().map(|w| {
                SelectItem::new(
                    ElementId::Name(format!("modal-rec-pay-wallet-{}", w.id).into()),
                    w.id.to_string(),
                    w.name.clone(),
                )
            }))
            .on_value_change(move |val: &SharedString, _window, cx| {
                if let Ok(wid) = Uuid::parse_str(val.as_ref()) {
                    view.update(cx, |this, cx| {
                        this.state.entity_form.recurring_pay_wallet_id = Some(wid);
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
            .child(Label::new(label).theme(theme))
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
